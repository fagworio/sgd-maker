# ADR 0001 — Integração com o editor RPG Maker 2003

- **Status:** investigação; decisão de implementação adiada
- **Data:** 2026-12-11
- **Escopo:** R02 do [roadmap](../ROADMAP_RM2K3_AI_STUDIO.md)

## Contexto

O RPG Maker 2003 da Steam funciona no ambiente local, conforme informado pelo usuário. O core do SGD Maker deve continuar nativo no Ubuntu. O caminho de extensão do editor, porém, precisa de evidência sobre API, ABI, contexto do projeto e ciclo de vida antes de receber código ou alterar a instalação.

## Evidência observada

**Comprovado em documentação pública:**

- O changelog do [Maniacs Patch](https://bingshan1024.github.io/steam2003_maniacs/) registra plugins para o editor na release `241028`.
- O exemplo comunitário [ExtraCommands](https://wikiwiki.jp/viprpg-dev/2003/%E6%8B%A1%E5%BC%B5%E3%83%91%E3%83%83%E3%83%81/%E3%83%97%E3%83%A9%E3%82%B0%E3%82%A4%E3%83%B3) estende os comandos disponíveis no próprio patch. A compatibilidade publicada relaciona a release estável `241028` a `cmdcs.dll 241126`; isso é evidência para aquele plugin e combinação de versões.
- Um [guia de instalação](https://drifter-games.com/2024/Maniacs/) mostra carregamento por diretório `Plugin` e configuração no editor.
- O editor Steam local foi identificado anteriormente como PE32. Isso descreve o executável observado, não documenta uma ABI de extensão.

**Prova de transporte isolada — 2026-12-11:**

- Um cliente Windows PE32/i386 independente, compilado temporariamente com [Zig](https://github.com/ziglang/zig-pypi), rodou sob Wine 10 em prefixo temporário e completou envio e resposta TCP com um servidor Rust nativo limitado a `127.0.0.1`.
- A prova não usou nem iniciou o RPG Maker. Ela não demonstra loader Maniacs, API, ABI de plugin, contexto de seleção ou callbacks do editor.
- A instalação via Steam não foi modificada. O SHA-256 atual de `rpg2003.exe` corresponde ao valor registrado na inspeção inicial; o editor foi identificado como PE32/i386.

**SDK legado pesquisado:**

- O [repositório DynRPG](https://github.com/CherryDT/DynRPG) publica headers, documentação, loader e código do patch. Seu próprio guia usa projeto RPG_RT v1.08, requer modificar um runtime e descreve MinGW GCC 5.3.0. Essa base não foi aplicada à instalação Steam nem tratada como ABI compatível com o editor Steam observado.

**Não comprovado pelas fontes consultadas:**

- SDK ou ABI geral para plugins próprios, convenção de carregamento, exports ou callbacks suportados.
- Criação de uma janela AI Studio, acesso confiável ao projeto/mapa/evento selecionado ou notificações de save/reload.
- Compatibilidade do plugin com a instalação Steam sem patch, com Proton/Wine ou entre versões do editor.

Uma pasta `Plugin` e um exemplo funcional de extensão específica não comprovam esses contratos. O companion é uma aplicação externa e não deve ser descrito como plugin integrado.

## Opções

1. **Plugin Maniacs:** integração na janela do editor se ABI e contexto forem documentados e uma prova isolada confirmar o ciclo de vida.
2. **Win32 direto (hooks/injeção):** não adotado. O mecanismo não tem contrato suportado comprovado e criaria dependência de versão e riscos de estabilidade.
3. **Companion separado:** aplicação externa que abre um projeto salvo escolhido explicitamente pelo usuário. Pode reutilizar o core Rust; não oferece seleção automática nem equivale ao plugin.

## Decisão

Manter o modelo de domínio e o core no Rust nativo. Não instalar patch, não alterar o editor original e não declarar integração interna pronta. O adaptador de editor fica adiado até que exista documentação aplicável e prova reversível em cópia isolada. Um companion pode ser avaliado como produto separado, sem substituir esse gate.

## Consequências e próximo gate

- **R02 continua BLOCKED** para a integração de plugin.
- Nenhum patch ou binário de terceiros foi instalado nesta investigação.
- Para reabrir o gate: documentar versões e ABI, carregar uma extensão mínima em ambiente isolado, abrir uma ação/janela real, verificar o contexto obtido e testar fechar/reabrir sem interferir na instalação Steam.
- O transporte PE32↔Rust em loopback pode ser reaproveitado como base de teste para um companion. Ele não altera o estado **BLOCKED** do plugin; a escolha do companion como fallback de produto continua pendente de decisão explícita.

## Evolução read-only R05/R06 — 2026-12-11

O MCP e a bridge local podem atender ferramentas de leitura a partir de um caminho de projeto autorizado, sem carregar código no editor ou depender da seleção atual de mapa/evento. Essa leitura externa não muda a decisão acima: **R02 continua BLOCKED** para plugin integrado, callbacks e contexto do editor. O loopback autenticado da bridge é uma API de companion e não deve ser descrito como integração do editor.

Em 2026-12-12, o Codex Desktop já foi usado como cliente externo do MCP para autoria textual experimental, com aprovação/aplicação/undo limitados a uma linha em cópia QA. Esse fluxo externo não depende de R02 e não altera o estado `BLOCKED` do plugin interno. A homologação geral da fixture permanece incompleta.
