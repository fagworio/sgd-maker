#!/usr/bin/env bash
set -euo pipefail

if [[ $# -lt 1 || $# -gt 3 ]]; then
  printf 'Uso: %s PASTA_RPG_MAKER [codex|hermes|both] [PASTA_STAGING_EXTERNA]\n' "$0" >&2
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

staging_root=""
if [[ -n "${3:-}" ]]; then
  if [[ -L "$3" ]]; then
    printf 'A pasta de staging não pode ser um symlink.\n' >&2
    exit 2
  fi
  staging_root="$(realpath -e -- "$3")"
  if [[ ! -d "$staging_root" || "$staging_root" == / ]]; then
    printf 'A pasta de staging precisa existir e ser externa ao projeto.\n' >&2
    exit 2
  fi
  if [[ "$staging_root" == "$project_dir" || "$staging_root" == "$project_dir"/* || "$project_dir" == "$staging_root"/* ]]; then
    printf 'A pasta de staging deve ficar separada da raiz do projeto.\n' >&2
    exit 2
  fi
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
mcp_args=(--project "$project_dir")
if [[ -n "$staging_root" ]]; then
  mcp_args+=(--staging-root "$staging_root")
fi
if [[ "$agents" == codex || "$agents" == both ]]; then
  if codex mcp get "$server_name" >/dev/null 2>&1; then
    codex mcp remove "$server_name"
  fi
  codex mcp add "$server_name" -- "$mcp_server" "${mcp_args[@]}"
fi

if [[ "$agents" == hermes || "$agents" == both ]]; then
  if hermes mcp get "$server_name" >/dev/null 2>&1; then
    hermes mcp remove "$server_name"
  fi
  printf 'y\n' | hermes mcp add "$server_name" -- "$mcp_server" "${mcp_args[@]}"
  hermes mcp get "$server_name" >/dev/null
fi

printf 'MCP sgd-maker configurado para o projeto selecionado no cliente: %s.\n' "$agents"
if [[ -n "$staging_root" ]]; then
  printf 'Staging externo opt-in habilitado; nenhum apply ou undo foi ativado.\n'
fi
if [[ "$agents" == codex || "$agents" == both ]]; then
  printf 'Confirme a raiz no Codex com: codex mcp list\n'
fi
if [[ "$agents" == hermes || "$agents" == both ]]; then
  printf 'Confirme o perfil e a raiz no Hermes com: hermes profile list; hermes mcp list\n'
fi
