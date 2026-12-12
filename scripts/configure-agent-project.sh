#!/usr/bin/env bash
set -euo pipefail

if [[ $# -lt 1 || $# -gt 2 ]]; then
  printf 'Uso: %s PASTA_RPG_MAKER [codex|hermes|both]\n' "$0" >&2
  exit 2
fi

agents="${2:-codex}"
if [[ "$agents" != codex && "$agents" != hermes && "$agents" != both ]]; then
  printf 'Selecione codex, hermes ou both.\n' >&2
  exit 2
fi

project_dir="$(realpath -e -- "$1")"
if [[ ! -d "$project_dir" || "$project_dir" == / ]]; then
  printf 'O caminho selecionado não é uma pasta de projeto válida.\n' >&2
  exit 2
fi

for required_file in RPG_RT.ldb RPG_RT.lmt; do
  if [[ ! -f "$project_dir/$required_file" || -L "$project_dir/$required_file" ]]; then
    printf 'A pasta selecionada não contém um arquivo regular %s.\n' "$required_file" >&2
    exit 2
  fi
done

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)"
mcp_server="$repo_root/target/release/sgd-maker-mcp"
if [[ ! -x "$mcp_server" ]]; then
  printf 'Servidor MCP de release ausente. Execute: cargo build --release -p sgd-maker-mcp\n' >&2
  exit 1
fi

required_commands=(codex)
if [[ "$agents" == hermes ]]; then
  required_commands=(hermes)
elif [[ "$agents" == both ]]; then
  required_commands=(codex hermes)
fi

for command_name in "${required_commands[@]}"; do
  if ! command -v "$command_name" >/dev/null 2>&1; then
    printf 'Comando necessário não encontrado: %s\n' "$command_name" >&2
    exit 1
  fi
done

server_name=sgd-maker
if [[ "$agents" == codex || "$agents" == both ]]; then
  if codex mcp get "$server_name" >/dev/null 2>&1; then
    codex mcp remove "$server_name"
  fi
  codex mcp add "$server_name" -- "$mcp_server" --project "$project_dir"
fi

if [[ "$agents" == hermes || "$agents" == both ]]; then
  if hermes mcp get "$server_name" >/dev/null 2>&1; then
    hermes mcp remove "$server_name"
  fi
  printf 'y\n' | hermes mcp add "$server_name" -- "$mcp_server" --project "$project_dir"
  hermes mcp get "$server_name" >/dev/null
fi

printf 'MCP sgd-maker configurado para o projeto selecionado no cliente: %s.\n' "$agents"
if [[ "$agents" == codex || "$agents" == both ]]; then
  printf 'Confirme a raiz no Codex com: codex mcp list\n'
fi
if [[ "$agents" == hermes || "$agents" == both ]]; then
  printf 'Confirme o perfil e a raiz no Hermes com: hermes profile list; hermes mcp list\n'
fi
