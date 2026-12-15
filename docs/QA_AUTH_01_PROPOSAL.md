# QA-AUTH-01 — Autorização local de plano de homologação

**Estado:** proposta histórica; o produto escolheu e implementou uma modalidade mais simples, exclusivamente para QA descartável.
**Escopo original:** autorização humana em lote para várias operações em uma cópia descartável.
**Política atual:** ver [ADR 0011 — QA_AUTOMATIC](adr/0011-qa-automatic-disposable-mode.md). O modo novo não usa assinatura, FIDO2/WebAuthn ou infraestrutura de aprovação humana e nunca cria recibo humano. Ele não substitui as confirmações individuais do fluxo manual nem permite escrita em projetos reais.

O texto abaixo registra a alternativa criptográfica avaliada em 2026-12-15. Seus requisitos de autorização em lote e presença humana não são a política implementada nem requisitos pendentes do modo `QA_AUTOMATIC`.

## Problema

O Codex Desktop pode manter um App Server/MCP antigo após a configuração local mudar. Em 2026-12-15, o processo App Server observado iniciou em 2026-12-14 23:50:40, enquanto `~/.codex/config.toml` foi modificado em 2026-12-15 01:01:54 -0300. A configuração atual contém `approval_mode = "prompt"` nas quatro ferramentas de escrita do MCP QA, mas a conexão do Desktop não expõe um campo que confirme a política efetiva. Reiniciar somente a conexão MCP atualiza o filho MCP, mas não comprova que o host de aprovação recarregou a configuração.

**Correção de protocolo (2026-12-15):** os CLIs instalados (`0.175.0` e Desktop bundled `0.177.4`) incluem os métodos oficiais `mcpServerStatus/list` e `config/mcpServer/reload`. Uma nova sessão App Server listou as 21 ferramentas QA e aceitou reload. Isso não fornece um endpoint suportado para consultar ou recarregar a instância já ativa do Desktop a partir do doctor. Uma sessão TUI isolada confirmou que o CLI `0.175.0` mostra o prompt nativo para uma ferramenta sintética; a chamada foi cancelada. O Desktop ativo continua sem confirmação verificável de seu estado de aprovação.

Uma sessão interativa isolada do Codex CLI 0.175.0, com um MCP sintético sem acesso ao filesystem ou rede, apresentou a confirmação nativa `Allow the qa_probe MCP server to run tool "harmless_probe"?`. A chamada foi cancelada e não executou. Isso confirma que o CLI pode apresentar o prompt; não confirma o estado do host Desktop.

## Contrato proposto

### Plano imutável

Um `QaBatchPlan` em JSON canônico, validado pelo Project Core e Transaction Store, deve incluir:

- `schema_version`, `plan_id`, `created_at` e `expires_at`;
- raiz descartável em caminho canônico, identidade do projeto e revisão completa inicial;
- sequência ordenada de IDs de transação já staged, operação tipada por transação e hash do manifesto/bundle;
- para cada arquivo permitido, caminho relativo allowlisted e hash esperado antes/depois;
- limites explícitos de operações, arquivos, bytes escritos, tempo e tentativas;
- requisitos de execução: cópia marcada como descartável, editor/Test Play fechados e nenhuma rede ou comando do projeto;
- plano de restauração, hashes do estado inicial e limite de rollback por operação.

O hash do plano cobre a serialização canônica integral. Caminhos absolutos não são aceitos por operações; a raiz vem da autorização e cada caminho relativo deve pertencer a uma allowlist de arquivos tipados.

### Aprovação e execução

1. O agente prepara o plano e os bundles por mecanismos existentes. Isso não concede permissão de escrita.
2. Um autorizador local independente apresenta ao usuário a raiz, identidade/revisão, operações, textos/efeitos, hashes, limites, expiração e rollback. A confirmação deve ocorrer numa interface controlada pelo autorizador e vinculada ao hash exato do plano.
3. O autorizador assina um recibo limitado ao plano e à cópia descartável. A chave de assinatura não fica disponível ao processo MCP, ao modelo ou ao shell do agente. O mecanismo de chave deve exigir presença/confirmação do usuário pelo sistema operacional; um arquivo bearer/token ou socket protegido apenas por UID não satisfaz essa propriedade.
4. A camada de execução valida assinatura, expiração, uso único, raiz, identidade/revisão, todos os bundles e limites antes de cada operação. O Transaction Store continua responsável por backup, journal, apply, undo e recovery.
5. O consumo do recibo é atômico e registrado no journal. Um recibo usado, expirado, adulterado, copiado para outro root ou incompatível com qualquer hash/limite é rejeitado. Após interrupção, reconciliar por journal/hashes sem replay automático.
6. Rollback percorre somente operações já aplicadas, em ordem inversa, e só quando os hashes ainda correspondem ao estado produzido pelo plano. Divergência externa interrompe rollback sem sobrescrever o trabalho concorrente.

### Fronteira de confiança candidata (não homologada)

O agente pode propor e submeter um plano, mas não emitir, assinar, renovar ou ampliar uma autorização. A confirmação do usuário deve acontecer num processo de confiança separado do MCP. A assinatura não deve ser criada por uma ferramenta que o agente possa chamar sem interação. Se a plataforma local não oferecer um mecanismo verificável de presença do usuário e chave inacessível ao agente, o plano permanece apenas uma proposta e as confirmações individuais atuais continuam necessárias.

## Reuso e não objetivos

- Reusar Project Core para validar identidade, revisão, operações e ChangeSets.
- Reusar Transaction Store para bundles, hashes, backup, journal, aplicação, undo e recovery.
- Não adicionar escrita ao MCP padrão nem liberar projetos reais.
- Não mudar o contrato atual de approval/apply/undo antes de revisão formal, implementação e homologação deste contrato.
- Não interpretar o recibo como confirmação Codex por ferramenta; ele seria uma autorização local separada, com escopo QA limitado.

## Mapeamento às APIs atuais e lacunas

O código atual já fornece os limites que o plano deve compor, mas não possui uma operação em lote:

- `ProjectSession::open` fixa a raiz canônica, `project_id` e revisão; `refresh` e as verificações de invariância rejeitam identidade/revisão divergentes.
- `plan_change_set` aceita exatamente uma operação (`MAX_CHANGESET_OPERATIONS = 1`). Cada transação do lote deve, portanto, permanecer um preview e bundle separados; o plano de lote contém uma sequência explícita dessas transações, não um ChangeSet genérico com várias operações.
- `stage_preview` cria o bundle; `verify_staged_preview` relê e confere o bundle contra o recibo e os bytes de origem sem alterar staging/projeto.
- `record_human_approval` cria `HumanApprovalReceipt` para uma única `ApprovalReview`; `apply_staged_preview`, `undo_applied_preview` e `recover_transaction_cancellable` recebem contexto por transação. Esses recibos atuais não contêm assinatura/verificação de plano em lote, expiração, limites globais ou garantia de uso único para várias transações.

Consequentemente, um autorizador não pode chamar `record_human_approval` em nome do usuário nem fabricar seus recibos. Após a revisão formal, a implementação precisará adicionar uma via **aditiva e QA-only** no Transaction Store: tipo de autorização em lote assinado/verificável e consumo atômico ligado a cada transação, mantendo inalteradas as APIs MCP existentes e suas confirmações por chamada. O executor local deve verificar todo o plano/bundles primeiro, consumir o direito apenas no journal e reutilizar as rotinas internas de apply/undo/recovery. Qualquer falha de assinatura ou de vínculo deve falhar fechada antes de tocar na raiz.

Essa nova via constitui mudança no contrato transacional e exige revisão, testes e homologação antes de habilitação. Até lá, o autorizador é somente projeto e nenhum artefato de lote autoriza escrita.

O candidato de implementação é um executável separado `sgd-maker-qa-authorizer`, sem endpoint MCP e sem chave privada legível pelo processo do Codex. Ele recebe somente um identificador de plano, reabre o projeto descartável por `ProjectSession`, verifica cada bundle pelo Transaction Store e mostra as operações/hashes calculados localmente.

Para cumprir “não falsificável pelo agente”, um prompt gráfico sozinho, um arquivo com segredo, permissões Unix, um socket local ou um recibo bearer não bastam: um agente no mesmo usuário poderia emiti-lo ou acioná-lo. FIDO2/WebAuthn é apenas um candidato. A asserção WebAuthn assina `authenticatorData` e o hash de `clientDataJSON`; o desafio aleatório deve vincular o digest canônico do plano, audiência, validade e nonce. O verificador também confere origem/RP ID e exige os flags de presença e verificação do usuário (`UP` e `UV`). A validade e o uso único são regras do autorizador, não propriedades fornecidas pelo autenticador. A interface local precisa validar os bundles independentemente, mostrar o resumo completo ao usuário e só então iniciar a cerimônia. Um dispositivo que apenas confirma presença física não prova que a pessoa leu ou aprovou aquele plano.

O recibo de autorização pode ser armazenado externamente à raiz LCF e conter apenas chave/credencial pública identificadora, desafio, digest do plano, tempos, origem/RP ID verificados, flags `UP`/`UV` e assinatura. O executor valida a asserção e consome o nonce atomicamente antes de iniciar o lote. O journal de lote registra sequência e progresso; os journals já existentes continuam sendo a fonte por transação. Expiração bloqueia novas aplicações; se houver operações parciais, somente o rollback já autorizado e vinculado aos hashes permanece permitido para reconciliar com segurança.

Na inspeção local desta sessão, `lsusb` encontrou o dispositivo `1050:0407` descrito pelo sistema como “Yubico YubiKey 4/5 OTP+U2F+CCID”. Não havia `fido2-token`, `fido2-assert` nem `libfido2` acessível via `pkg-config`. Isso prova apenas que um dispositivo USB dessa família está conectado; não identifica com segurança o modelo/firmware, não comprova CTAP2 nem a flag `UV`, e não houve cerimônia ou cadastro de credencial. Portanto, FIDO2/WebAuthn continua não selecionado e não homologado.

Exemplo ilustrativo do payload assinado (sem uma chave, assinatura ou autorização real):

```json
{
  "contract_version": "qa-batch-plan/1",
  "plan_id": "<uuid>",
  "canonical_project_root": "<raiz-descartavel>",
  "project": {
    "name": "<nome>",
    "id": "sha256:<digest>",
    "initial_revision": "sha256:<digest>"
  },
  "transactions": [
    {
      "sequence": 1,
      "transaction_id": "<id-staged>",
      "operation_sha256": "sha256:<digest>",
      "manifest_sha256": "sha256:<digest>",
      "files": [
        {
          "relative_path": "MapNNNN.lmu",
          "before_sha256": "sha256:<digest>",
          "after_sha256": "sha256:<digest>"
        }
      ]
    }
  ],
  "limits": {
    "max_transactions": 1,
    "max_files": 1,
    "max_total_bytes": 0,
    "deadline_seconds": 0
  },
  "rollback": {
    "strategy": "undo_applied_prefix_in_reverse",
    "expected_initial_project_revision": "sha256:<digest>"
  },
  "expires_at": "<RFC3339>"
}
```

Os valores zero/placeholder acima são marcadores de schema, não defaults executáveis. O plano real terá limites explícitos, aprovados pelo usuário; ausência de limite, wildcard de caminho, transação fora da lista ou hash desconhecido torna o plano inválido. O `plan_id` não é uma autorização: somente uma asserção criptográfica válida, recém-consumida e emitida com presença humana libera a execução QA.

## Testes exigidos antes de implementação ser considerada homologada

- assinatura/recibo válido para plano inalterado e root descartável;
- rejeitar alteração de campo, manifesto, bundle, hash, revisão, sequência, limites, root, symlink, expiração e operação não suportada;
- rejeitar recibo revogado, repetido, copiado e consumo concorrente;
- interromper em cada fronteira do journal e provar reconciliação sem replay;
- undo do prefixo aplicado somente com hashes esperados; recusar rollback após edição externa;
- afirmar que plano/recibo ausentes ou não verificados nunca habilitam escrita;
- testes de integração em fixtures sintéticas e, depois, em clone descartável separado da transação B04A preservada.

## Decisões pendentes de revisão

1. Aprovar ou rejeitar o modelo de autorização em lote separado das confirmações Codex atuais.
2. Escolher um mecanismo de assinatura local com presença verificável do usuário, sem expor chave ao agente.
3. Definir limites máximos de plano e política de expiração.
4. Somente após as decisões, registrar ADR, implementar o autorizador e testar em fixtures sintéticas.

## Estado B04A

Esta proposta de autorização em lote foi substituída pela decisão mais simples registrada no [ADR 0011](adr/0011-qa-automatic-disposable-mode.md). A transação original `tx-2fe7763f59d0acafa7f96c43` continua preservada no estado `staged`; sua saída recalculada divergiu do hash registrado, então ela não foi aprovada nem aplicada. A transação compatível `tx-910e0eab21cd2a770dd8dd8f` completou autorização automática de QA, apply, Test Play das duas páginas, Undo e restauração dos hashes. A autorização e o journal indicam `qa_automatic`; nenhum recibo de aprovação humana foi criado. Evidências e capturas estão na cópia persistente local descrita no ADR 0011.
