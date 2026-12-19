"""Coleta métricas diárias do DocTeX no GitHub e envia relatório por e-mail via SMTP TLS.

Usa exclusivamente a biblioteca padrão do Python (3.11+).
Nunca imprime credenciais nem endereços de e-mail pessoais nos logs.
"""
from __future__ import annotations

import argparse
from datetime import datetime, timedelta, timezone
from email.mime.multipart import MIMEMultipart
from email.mime.text import MIMEText
from html import escape
import json
import os
import smtplib
import ssl
import sys
from typing import Any
from urllib.error import HTTPError, URLError
from urllib.request import Request, urlopen

BRT = timezone(timedelta(hours=-3))
API_BASE = "https://api.github.com"


def classify_platform(asset_name: str) -> str:
    lower = asset_name.lower()
    if lower == "sha256sums.txt":
        return "Checksums"
    if "cli" in lower:
        if "macos" in lower:
            return "CLI (macOS)"
        if "windows" in lower:
            return "CLI (Windows)"
        if "linux" in lower:
            return "CLI (Linux)"
        return "CLI"
    if lower.endswith(".dmg"):
        return "Desktop macOS"
    if lower.endswith((".exe", ".msi")):
        return "Desktop Windows"
    if lower.endswith((".deb", ".appimage")):
        return "Desktop Linux"
    return "Outros"


def parse_iso_utc(raw: str | None) -> datetime | None:
    if not raw:
        return None
    try:
        return datetime.fromisoformat(raw.replace("Z", "+00:00")).astimezone(timezone.utc)
    except ValueError:
        return None


def summarize_releases(releases: list[dict[str, Any]]) -> dict[str, Any]:
    total_downloads = 0
    by_platform: dict[str, int] = {}
    assets_rows: list[dict[str, Any]] = []

    for rel in releases:
        if rel.get("draft"):
            continue
        tag = str(rel.get("tag_name") or "")
        for asset in rel.get("assets") or []:
            name = str(asset.get("name") or "")
            count = int(asset.get("download_count") or 0)
            platform = classify_platform(name)
            if platform != "Checksums":
                total_downloads += count
                by_platform[platform] = by_platform.get(platform, 0) + count
            assets_rows.append(
                {
                    "tag": tag,
                    "name": name,
                    "platform": platform,
                    "downloads": count,
                }
            )

    assets_rows.sort(key=lambda r: (r["tag"], r["platform"], r["name"]))
    return {
        "total_downloads": total_downloads,
        "by_platform": dict(sorted(by_platform.items())),
        "assets": assets_rows,
    }


def filter_recent_items(
    items: list[dict[str, Any]],
    since_utc: datetime,
    date_field: str = "created_at",
) -> list[dict[str, Any]]:
    recent: list[dict[str, Any]] = []
    for item in items:
        dt = parse_iso_utc(item.get(date_field))
        if dt is not None and dt >= since_utc:
            recent.append(item)
    return recent


def github_get_json(url: str, token: str | None) -> Any:
    headers = {
        "Accept": "application/vnd.github+json",
        "User-Agent": "DocTeX-Daily-Report",
        "X-GitHub-Api-Version": "2022-11-28",
    }
    if token:
        headers["Authorization"] = f"Bearer {token}"
    req = Request(url, headers=headers)
    with urlopen(req, timeout=20) as resp:
        return json.loads(resp.read().decode("utf-8"))


def github_graphql(query: str, variables: dict[str, Any], token: str | None) -> dict[str, Any]:
    if not token:
        return {}
    payload = json.dumps({"query": query, "variables": variables}).encode("utf-8")
    headers = {
        "Accept": "application/vnd.github+json",
        "Authorization": f"Bearer {token}",
        "Content-Type": "application/json",
        "User-Agent": "DocTeX-Daily-Report",
    }
    req = Request(f"{API_BASE}/graphql", data=payload, headers=headers, method="POST")
    with urlopen(req, timeout=20) as resp:
        return json.loads(resp.read().decode("utf-8"))


def fetch_recent_discussions(owner: str, name: str, token: str | None, since_utc: datetime) -> list[dict[str, Any]]:
    query = """
    query($owner: String!, $name: String!) {
      repository(owner: $owner, name: $name) {
        discussions(first: 20, orderBy: {field: CREATED_AT, direction: DESC}) {
          nodes {
            number
            title
            url
            createdAt
            author { login }
            category { name }
          }
        }
      }
    }
    """
    try:
        data = github_graphql(query, {"owner": owner, "name": name}, token)
    except (HTTPError, URLError, ValueError):
        return []
    nodes = (
        data.get("data", {})
        .get("repository", {})
        .get("discussions", {})
        .get("nodes")
        or []
    )
    out: list[dict[str, Any]] = []
    for node in nodes:
        dt = parse_iso_utc(node.get("createdAt"))
        if dt is not None and dt >= since_utc:
            out.append(
                {
                    "number": node.get("number"),
                    "title": str(node.get("title") or ""),
                    "url": str(node.get("url") or ""),
                    "author": str((node.get("author") or {}).get("login") or "ghost"),
                    "category": str((node.get("category") or {}).get("name") or "General"),
                }
            )
    return out


def collect_metrics(repo: str, token: str | None, now_utc: datetime | None = None) -> dict[str, Any]:
    now = now_utc or datetime.now(timezone.utc)
    since = now - timedelta(hours=24)
    owner, name = repo.split("/", 1)

    repo_data = github_get_json(f"{API_BASE}/repos/{repo}", token)
    releases = github_get_json(f"{API_BASE}/repos/{repo}/releases?per_page=10", token)
    raw_issues = github_get_json(
        f"{API_BASE}/repos/{repo}/issues?state=open&sort=created&direction=desc&per_page=30",
        token,
    )

    open_issues = [i for i in raw_issues if "pull_request" not in i]
    open_prs = [i for i in raw_issues if "pull_request" in i]
    new_issues = [
        {
            "number": i.get("number"),
            "title": str(i.get("title") or ""),
            "url": str(i.get("html_url") or ""),
            "author": str((i.get("user") or {}).get("login") or "ghost"),
            "labels": [str(lbl.get("name") or "") for lbl in (i.get("labels") or [])],
        }
        for i in filter_recent_items(open_issues, since)
    ]
    new_prs = [
        {
            "number": p.get("number"),
            "title": str(p.get("title") or ""),
            "url": str(p.get("html_url") or ""),
            "author": str((p.get("user") or {}).get("login") or "ghost"),
        }
        for p in filter_recent_items(open_prs, since)
    ]
    new_discussions = fetch_recent_discussions(owner, name, token, since)

    traffic: dict[str, Any] | None = None
    try:
        views = github_get_json(f"{API_BASE}/repos/{repo}/traffic/views", token)
        clones = github_get_json(f"{API_BASE}/repos/{repo}/traffic/clones", token)
        traffic = {
            "views_14d": int(views.get("count") or 0),
            "unique_visitors_14d": int(views.get("uniques") or 0),
            "clones_14d": int(clones.get("count") or 0),
            "unique_cloners_14d": int(clones.get("uniques") or 0),
        }
    except (HTTPError, URLError, ValueError):
        traffic = None

    rel_summary = summarize_releases(releases)
    return {
        "repo": repo,
        "generated_at_brt": now.astimezone(BRT).strftime("%d/%m/%Y %H:%M BRT"),
        "date_brt": now.astimezone(BRT).strftime("%d/%m/%Y"),
        "stars": int(repo_data.get("stargazers_count") or 0),
        "forks": int(repo_data.get("forks_count") or 0),
        "watchers": int(repo_data.get("subscribers_count") or 0),
        "open_issues_count": len(open_issues),
        "open_prs_count": len(open_prs),
        "releases": rel_summary,
        "new_issues_24h": new_issues,
        "new_prs_24h": new_prs,
        "new_discussions_24h": new_discussions,
        "traffic": traffic,
    }


def build_subject(metrics: dict[str, Any]) -> str:
    dl = metrics["releases"]["total_downloads"]
    stars = metrics["stars"]
    new_i = len(metrics["new_issues_24h"])
    new_d = len(metrics["new_discussions_24h"])
    return (
        f"[DocTeX] Relatório Diário ({metrics['date_brt']}) • "
        f"{dl} downloads | {stars} estrelas | {new_i} novas issues | {new_d} discussões"
    )


def build_text_body(metrics: dict[str, Any]) -> str:
    rel = metrics["releases"]
    lines = [
        f"DocTeX — Relatório Diário ({metrics['generated_at_brt']})",
        f"Repositório: https://github.com/{metrics['repo']}",
        "Site oficial: https://lsodias.github.io/DocTeX/",
        "",
        "=== RESUMO GERAL ===",
        f"- Downloads totais (sem checksums): {rel['total_downloads']}",
        f"- Estrelas: {metrics['stars']} | Forks: {metrics['forks']} | Watchers: {metrics['watchers']}",
        f"- Issues abertas: {metrics['open_issues_count']} | PRs abertos: {metrics['open_prs_count']}",
    ]

    if metrics.get("traffic"):
        tr = metrics["traffic"]
        lines.append(
            f"- Tráfego (14 dias): {tr['views_14d']} visitas ({tr['unique_visitors_14d']} únicos) | "
            f"{tr['clones_14d']} clones ({tr['unique_cloners_14d']} únicos)"
        )

    lines.append("")
    lines.append("=== DOWNLOADS POR PLATAFORMA ===")
    if rel["by_platform"]:
        for plat, count in rel["by_platform"].items():
            lines.append(f"- {plat}: {count}")
    else:
        lines.append("- Nenhum download registrado.")

    lines.append("")
    lines.append("=== DETALHE POR ARQUIVO ===")
    for asset in rel["assets"]:
        lines.append(f"- [{asset['tag']}] {asset['name']}: {asset['downloads']}")

    lines.append("")
    lines.append(f"=== NOVAS ISSUES NAS ÚLTIMAS 24H ({len(metrics['new_issues_24h'])}) ===")
    if metrics["new_issues_24h"]:
        for item in metrics["new_issues_24h"]:
            lbls = ", ".join(item["labels"]) if item["labels"] else "sem labels"
            lines.append(f"- #{item['number']} {item['title']} (@{item['author']} | {lbls}) -> {item['url']}")
    else:
        lines.append("- Nenhuma nova issue nas últimas 24h.")

    lines.append("")
    lines.append(f"=== NOVAS DISCUSSÕES NAS ÚLTIMAS 24H ({len(metrics['new_discussions_24h'])}) ===")
    if metrics["new_discussions_24h"]:
        for item in metrics["new_discussions_24h"]:
            lines.append(
                f"- #{item['number']} [{item['category']}] {item['title']} (@{item['author']}) -> {item['url']}"
            )
    else:
        lines.append("- Nenhuma nova discussão nas últimas 24h.")

    lines.append("")
    lines.append(f"=== NOVOS PULL REQUESTS NAS ÚLTIMAS 24H ({len(metrics['new_prs_24h'])}) ===")
    if metrics["new_prs_24h"]:
        for item in metrics["new_prs_24h"]:
            lines.append(f"- #{item['number']} {item['title']} (@{item['author']}) -> {item['url']}")
    else:
        lines.append("- Nenhum novo PR nas últimas 24h.")

    return "\n".join(lines) + "\n"


def build_html_body(metrics: dict[str, Any]) -> str:
    rel = metrics["releases"]
    platform_rows = "".join(
        f"<tr><td style='padding:6px 10px;border-bottom:1px solid #e2e8f0;'>{escape(plat)}</td>"
        f"<td style='padding:6px 10px;border-bottom:1px solid #e2e8f0;text-align:right;font-weight:700;'>{count}</td></tr>"
        for plat, count in rel["by_platform"].items()
    ) or "<tr><td colspan='2' style='padding:8px;color:#64748b;'>Nenhum download registrado.</td></tr>"

    asset_rows = "".join(
        f"<tr><td style='padding:5px 10px;border-bottom:1px solid #e2e8f0;font-family:monospace;font-size:12px;'>{escape(a['tag'])}</td>"
        f"<td style='padding:5px 10px;border-bottom:1px solid #e2e8f0;font-family:monospace;font-size:12px;'>{escape(a['name'])}</td>"
        f"<td style='padding:5px 10px;border-bottom:1px solid #e2e8f0;text-align:right;font-weight:700;'>{a['downloads']}</td></tr>"
        for a in rel["assets"]
    )

    def render_list(items: list[dict[str, Any]], empty_msg: str, is_disc: bool = False) -> str:
        if not items:
            return f"<p style='color:#64748b;margin:6px 0;'>{escape(empty_msg)}</p>"
        rows = []
        for it in items:
            extra = f" [{escape(it['category'])}]" if is_disc else ""
            rows.append(
                f"<li style='margin:6px 0;'>"
                f"<a href='{escape(it['url'])}' style='color:#0f4c81;font-weight:600;text-decoration:none;'>"
                f"#{it['number']}{extra} {escape(it['title'])}</a> "
                f"<span style='color:#64748b;font-size:12px;'>por @{escape(it['author'])}</span></li>"
            )
        return "<ul style='padding-left:18px;margin:8px 0;'>" + "".join(rows) + "</ul>"

    traffic_html = ""
    if metrics.get("traffic"):
        tr = metrics["traffic"]
        traffic_html = (
            f"<p style='background:#f1f5f9;padding:10px 14px;border-radius:8px;font-size:13px;'>"
            f"<strong>Tráfego do repositório (14 dias):</strong> {tr['views_14d']} visitas "
            f"({tr['unique_visitors_14d']} visitantes únicos) • {tr['clones_14d']} clones "
            f"({tr['unique_cloners_14d']} únicos).</p>"
        )

    return f"""<!doctype html>
<html lang="pt-BR">
<body style="font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif;background:#f8fafc;color:#0f172a;padding:20px;margin:0;">
  <div style="max-width:680px;margin:0 auto;background:#ffffff;border:1px solid #e2e8f0;border-radius:12px;overflow:hidden;">
    <div style="background:linear-gradient(135deg,#0b1f3a,#0d9488);color:#ffffff;padding:20px 24px;">
      <h1 style="margin:0;font-size:20px;">DocTeX — Relatório Diário</h1>
      <p style="margin:4px 0 0;font-size:13px;opacity:0.9;">{escape(metrics['generated_at_brt'])} • {escape(metrics['repo'])}</p>
    </div>
    <div style="padding:20px 24px;">
      <table style="width:100%;border-collapse:separate;border-spacing:8px;margin:0 -8px 16px;">
        <tr>
          <td style="background:#f8fafc;border:1px solid #e2e8f0;border-radius:8px;padding:12px;text-align:center;">
            <div style="font-size:11px;color:#64748b;text-transform:uppercase;">Downloads</div>
            <div style="font-size:22px;font-weight:800;color:#0d9488;">{rel['total_downloads']}</div>
          </td>
          <td style="background:#f8fafc;border:1px solid #e2e8f0;border-radius:8px;padding:12px;text-align:center;">
            <div style="font-size:11px;color:#64748b;text-transform:uppercase;">Estrelas</div>
            <div style="font-size:22px;font-weight:800;color:#0f4c81;">{metrics['stars']}</div>
          </td>
          <td style="background:#f8fafc;border:1px solid #e2e8f0;border-radius:8px;padding:12px;text-align:center;">
            <div style="font-size:11px;color:#64748b;text-transform:uppercase;">Forks</div>
            <div style="font-size:22px;font-weight:800;">{metrics['forks']}</div>
          </td>
          <td style="background:#f8fafc;border:1px solid #e2e8f0;border-radius:8px;padding:12px;text-align:center;">
            <div style="font-size:11px;color:#64748b;text-transform:uppercase;">Issues Abertas</div>
            <div style="font-size:22px;font-weight:800;">{metrics['open_issues_count']}</div>
          </td>
        </tr>
      </table>

      {traffic_html}

      <h2 style="font-size:15px;margin:18px 0 8px;">Downloads por Plataforma</h2>
      <table style="width:100%;border-collapse:collapse;font-size:13px;">{platform_rows}</table>

      <h2 style="font-size:15px;margin:18px 0 8px;">Detalhe por Arquivo</h2>
      <table style="width:100%;border-collapse:collapse;font-size:13px;">{asset_rows}</table>

      <h2 style="font-size:15px;margin:18px 0 6px;">Novas Issues nas últimas 24h ({len(metrics['new_issues_24h'])})</h2>
      {render_list(metrics['new_issues_24h'], 'Nenhuma nova issue nas últimas 24h.')}

      <h2 style="font-size:15px;margin:18px 0 6px;">Novas Discussões nas últimas 24h ({len(metrics['new_discussions_24h'])})</h2>
      {render_list(metrics['new_discussions_24h'], 'Nenhuma nova discussão nas últimas 24h.', is_disc=True)}

      <h2 style="font-size:15px;margin:18px 0 6px;">Novos Pull Requests nas últimas 24h ({len(metrics['new_prs_24h'])})</h2>
      {render_list(metrics['new_prs_24h'], 'Nenhum novo Pull Request nas últimas 24h.')}

      <p style="margin-top:22px;padding-top:14px;border-top:1px solid #e2e8f0;font-size:12px;color:#64748b;">
        Links rápidos:
        <a href="https://lsodias.github.io/DocTeX/" style="color:#0f4c81;">Site Oficial</a> •
        <a href="https://github.com/{escape(metrics['repo'])}/issues" style="color:#0f4c81;">Issues</a> •
        <a href="https://github.com/{escape(metrics['repo'])}/discussions" style="color:#0f4c81;">Discussions</a> •
        <a href="https://github.com/{escape(metrics['repo'])}/graphs/traffic" style="color:#0f4c81;">Traffic</a>
      </p>
    </div>
  </div>
</body>
</html>
"""


def send_email_smtp(
    host: str,
    port: int,
    username: str,
    password: str,
    recipient: str,
    subject: str,
    text_body: str,
    html_body: str,
) -> None:
    if not host or not username or not password or not recipient:
        raise ValueError("configuração SMTP incompleta")
    if port not in (465, 587):
        raise ValueError("use porta TLS segura 465 (SMTPS) ou 587 (STARTTLS)")

    msg = MIMEMultipart("alternative")
    msg["Subject"] = subject
    msg["From"] = f"DocTeX Bot <{username}>"
    msg["To"] = recipient
    msg.attach(MIMEText(text_body, "plain", "utf-8"))
    msg.attach(MIMEText(html_body, "html", "utf-8"))

    context = ssl.create_default_context()
    if port == 465:
        with smtplib.SMTP_SSL(host, port, timeout=30, context=context) as server:
            server.login(username, password)
            server.sendmail(username, [recipient], msg.as_string())
    else:
        with smtplib.SMTP(host, port, timeout=30) as server:
            server.ehlo()
            server.starttls(context=context)
            server.ehlo()
            server.login(username, password)
            server.sendmail(username, [recipient], msg.as_string())


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", default=os.getenv("GITHUB_REPOSITORY", "lsodias/DocTeX"))
    parser.add_argument("--dry-run", action="store_true", help="imprime o relatório em texto sem enviar e-mail")
    args = parser.parse_args(argv)

    token = os.getenv("METRICS_TOKEN") or os.getenv("GITHUB_TOKEN")
    metrics = collect_metrics(args.repo, token)
    subject = build_subject(metrics)
    text_body = build_text_body(metrics)
    html_body = build_html_body(metrics)

    if args.dry_run:
        print(subject)
        print("-" * 60)
        print(text_body)
        return 0

    host = (os.getenv("SMTP_HOST") or "smtp.gmail.com").strip()
    port = int((os.getenv("SMTP_PORT") or "465").strip())
    user = (os.getenv("SMTP_USER") or "").strip()
    password = (os.getenv("SMTP_PASS") or "").strip()
    recipient = (os.getenv("REPORT_EMAIL_TO") or "").strip()

    if not all((host, user, password, recipient)):
        print(
            "Aviso: secrets SMTP_USER, SMTP_PASS e REPORT_EMAIL_TO ainda não configurados. "
            "Cadastre-os em Settings -> Secrets and variables -> Actions para ativar o envio diário."
        )
        return 0

    send_email_smtp(host, port, user, password, recipient, subject, text_body, html_body)
    print(f"Relatório diário enviado com sucesso ({subject}).")
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (ValueError, OSError, smtplib.SMTPException) as err:
        sys.exit(f"Falha ao gerar/enviar relatório diário: {err}")
