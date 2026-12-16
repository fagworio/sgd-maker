# ADR 0019: Catálogos LDB tipados e somente leitura

- Status: accepted
- Data: 2026-12-16

## Contexto

R10 precisa expor registros do banco para análise contextual sem despejar o `RPG_RT.ldb` inteiro. O Project Core já converte o LDB com `lcf2xml`/liblcf e já interpreta atores, switches e variáveis. Os modelos do LDB contêm muito mais campos e extensões do que essa primeira camada precisa publicar; o modelo semântico não é lossless e não pode ser usado para reserialização.

## Decisão

Manter Rust como núcleo e publicar dois métodos MCP read-only no envelope atual `1.0`:

- `database_catalog_list(category, offset, limit)` para `classes`, `skills`, `equipment`, `items`, `enemies`, `troops`, `states` e `animations`.
- `database_record_read(category, id)` para ler um único registro selecionado.

As respostas usam structs Rust por domínio e incluem apenas campos explicitamente extraídos do XML convertido. `equipment` é uma visão do catálogo de `Item` filtrada pelos tipos liblcf 1–5 (arma, escudo, armadura, elmo e acessório). Evidências de Proposal identificam esses registros como `category:id` e são resolvidas contra os IDs do snapshot corrente.

Listagens são paginadas de 1 a 100 registros e continuam sujeitas ao limite de resposta existente. Categorias fora da allowlist, IDs inexistentes, páginas inválidas e referências de evidência não observadas são rejeitados. O LDB completo, campos não publicados, extensões e chunks opacos não são expostos.

## Consequências e limites

- A API ajuda a comparar atores e localizar referências já existentes; não cria, altera, apaga ou reserializa dados.
- Um campo omitido significa “não publicado por este contrato”, não valor vazio ou ausência no arquivo.
- A conversão `lcf2xml` continua sendo uma representação de leitura e pode descartar informação; não é prova de round-trip nem de preservação binária.
- O catálogo ativo do Codex Desktop precisa ser reiniciado para anunciar as ferramentas novas. Implementação, testes sintéticos e build não comprovam os conteúdos dos registros do projeto real; essa validação requer o processo MCP atualizado e snapshot consistente.
- Qualquer escrita LDB permanece bloqueada até evidência versionada de preservação dos bytes/registros não afetados, teste no editor/runtime original, validação transacional e escopo de operação próprio.
