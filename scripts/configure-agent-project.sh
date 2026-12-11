#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 1 ]]; then
  printf 'Uso: %s PASTA_RPG_MAKER\n' "$0" >&2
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

for command_name in codex hermes; do
  if ! command -v "$command_name" >/dev/null 2>&1; then
    printf 'Comando necessário não encontrado: %s\n' "$command_name" >&2
    exit 1
  fi
done

server_name=sgd-maker
if codex mcp get "$server_name" >/dev/null 2>&1; then
  codex mcp remove "$server_name"
fi
if hermes mcp get "$server_name" >/dev/null 2>&1; then
  hermes mcp remove "$server_name"
fi

codex mcp add "$server_name" -- "$mcp_server" --project "$project_dir"
printf 'y\n' | hermes mcp add "$server_name" -- "$mcp_server" --project "$project_dir"
hermes mcp get "$server_name" >/dev/null

printf 'MCP sgd-maker configurado para o projeto explicitamente selecionado.\n'
printf 'Confirme a raiz e o perfil ativo com: codex mcp list; hermes profile list; hermes mcp list\n'
