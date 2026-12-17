use crate::*;
use sgd_maker_project_core::passability::MapPassabilityQuery;
pub mod changeset;
pub mod inspect;
pub mod narrative;
pub mod proposal;

use crate::{
    ChangeSetPreviewArgs, DatabaseCatalogArgs, DatabaseRecordArgs, EventArgs, IdArgs, PageArgs,
    ProposalArgs, SwitchUsageArgs, VariableUsageArgs, core_error_result, error_result, parse,
    parse_empty, success_result,
};
use changeset::*;
use inspect::*;
use narrative::*;
use proposal::*;
use rmcp::model::{CallToolResult, JsonObject, Tool, ToolAnnotations};
use serde_json::{Value, json};
use sgd_maker_project_core::ProjectSession;
use std::sync::Arc;

#[cfg(test)]
pub(crate) fn tool_catalog(staging_enabled: bool, writing_enabled: bool) -> Vec<Tool> {
    tool_catalog_for_mode(staging_enabled, writing_enabled, false, false)
}

pub(crate) fn tool_catalog_for_mode(
    staging_enabled: bool,
    writing_enabled: bool,
    qa_automatic: bool,
    narrative_memory_enabled: bool,
) -> Vec<Tool> {
    let mut tools = vec![
        tool(
            "project_inspect",
            "Resumo e diagnóstico semântico do projeto.",
            inspect::schema(&[]),
        ),
        stateful_tool(
            "project_refresh",
            "Atualiza a revisão em memória do mesmo projeto após salvamento externo; não altera arquivos.",
            inspect::schema(&[]),
        ),
        tool(
            "map_list",
            "Lista metadados de mapas com paginação.",
            page_schema(),
        ),
        tool(
            "map_read",
            "Lê metadados, dimensões e eventos resumidos de um mapa pelo ID; não informa passabilidade dos tiles.",
            id_schema(),
        ),
        tool(
            "map_passability",
            "Analisa movimento, rota intramapa ou posições candidatas para NPC usando camadas, máscaras do ChipSet e runtime_state explícito de switches, variáveis, itens e atores. Rotas podem simular ocupação hipotética; candidatos com origem verificam acesso a um tile adjacente mantendo o tile do NPC bloqueado. O raio Manhattan de candidatos envolve apenas os eixos cíclicos configurados em scroll_type e deduplica posições pela menor distância. UNKNOWN significa dados ou semântica insuficientes; timers e efeitos de eventos não são executados. Não escreve arquivos.",
            map_passability_schema(),
        ),
        tool(
            "npc_candidate_plan",
            "Planeja em memória um NPC novo estacionário ou com rota cardinal explícita, verificando posição, acesso adjacente e cada aresta da rota na mesma revisão. A prova cobre passabilidade estática; obstáculos dinâmicos do runtime não são simulados. Não cria bytes LCF, staging, aprovação ou escrita.",
            npc_candidate_plan_schema(),
        ),
        tool(
            "event_read",
            "Lê um evento e suas páginas e comandos pelo ID do mapa e evento.",
            object_schema(
                &[
                    ("map_id", "integer", "ID do mapa."),
                    ("event_id", "integer", "ID do evento dentro do mapa."),
                ],
                &["map_id", "event_id"],
            ),
        ),
        tool(
            "actor_list",
            "Lista identidade, classe, níveis, coordenadas de batalha e referências visuais/equipamento com paginação.",
            page_schema(),
        ),
        tool("actor_read", "Lê um personagem pelo ID.", id_schema()),
        tool(
            "database_catalog_list",
            "Lista registros tipados de classe, habilidade, equipamento, item, inimigo, tropa, estado, animação comum ou pose de batalha RM2K3, com paginação e campos resumidos permitidos.",
            database_catalog_schema(),
        ),
        tool(
            "database_record_read",
            "Lê campos tipados permitidos de um único registro do LDB por categoria e ID; não expõe nem serializa o arquivo inteiro. Para battler_animations, inclui poses com IDs, nomes e nomes de battler referenciados no LDB; isso não comprova que os arquivos existam no projeto ou RTP.",
            database_record_schema(),
        ),
        tool(
            "switch_list",
            "Lista switches com paginação.",
            page_schema(),
        ),
        tool(
            "switch_usage",
            "Consulta read-only referências potenciais a um switch em campos LDB explícitos, condições de página e parâmetros de comandos dos eventos convertidos de RPG_RT.ldb e mapas LMU. Valores numéricos coincidentes são possíveis referências e podem ser falsos positivos. no_references_found_in_complete_scan cobre apenas dados LCF convertidos, quando a conversão e auditorias estão completas; não cobre extensões externas ao LCF. Com switch_id, retorna localizações limitadas; sem ID, lista contagens paginadas.",
            switch_usage_schema(),
        ),
        tool(
            "variable_list",
            "Lista variáveis com paginação.",
            page_schema(),
        ),
        tool(
            "variable_usage",
            "Consulta read-only referências potenciais a uma variável nos parâmetros de comandos, condições de página e escapes \\V[n] dos eventos convertidos de RPG_RT.ldb e mapas LMU. Valores numéricos coincidentes são possíveis referências e podem ser falsos positivos. no_references_found_in_complete_scan cobre apenas os dados de evento LCF convertidos, quando a conversão e as auditorias estão completas; não cobre extensões externas ao LCF. Com variable_id, retorna localizações limitadas; sem ID, lista contagens paginadas.",
            variable_usage_schema(),
        ),
        tool(
            "asset_list",
            "Lista referências a recursos identificadas pelo leitor semântico; não lê bytes de assets.",
            page_schema(),
        ),
        tool(
            "lcf_audit",
            "Audita um arquivo LCF já autorizado na raiz do projeto.",
            object_schema(
                &[(
                    "file",
                    "string",
                    "Nome exato do RPG_RT.ldb, RPG_RT.lmt ou Map<ID>.lmu autorizado.",
                )],
                &["file"],
            ),
        ),
        tool(
            "project_validate",
            "Retorna diagnósticos semânticos e auditoria estrutural LCF; não habilita escrita.",
            inspect::schema(&[]),
        ),
        tool(
            "proposal_validate",
            "Valida um draft read-only v1, revisão, referências de mapa/ator/switch/variável, ocupação e limites de coordenadas de NPC, erros semânticos do projeto e IDs de registros citados como evidência. As frases de observação da evidência não são verificadas. A raiz exige contract_version, project_id, project_revision, kind, title, summary, evidence, proposal, assumptions, open_questions, status e human_review_required. Não confirma passabilidade nem aplica alterações.",
            proposal_args_schema(),
        ),
        tool(
            "change_set_preview",
            "Valida uma proposta conceitual antes de planejar em memória uma substituição de diálogo, a criação de um evento NPC do zero, a renomeação tipada de um ator existente, database.actor.create ou database.skill.create. Criação de ator e de habilidade podem ser staged apenas em cópia QA descartável marcada; o approval/apply automático de QA permanece opt-in e limitado ao allowlist do Transaction Store, sem produzir aprovação humana. Para NPC, exige candidato atual com passabilidade PASSABLE, origem, estado de runtime e charset existente. Para renomeação de ator, exige nome atual exato e prova Windows-1252 vinculada à revisão. Retorna hashes e diff limitado; não grava nem aplica alterações.",
            change_set_preview_args_schema(),
        ),
    ];
    if narrative_memory_enabled {
        tools.push(tool(
            "narrative_memory_search",
            "Busca memória local tipada apenas para o projeto autorizado. Retorna revisão/freshness e contexto JSON limitado; não lê nem altera arquivos do jogo.",
            narrative_memory_search_schema(),
        ));
        tools.push(stateful_tool(
            "narrative_memory_sync",
            "Deriva fatos do snapshot completo do Project Core e os sincroniza atomicamente no SQLite privado fixado no startup. Para uma revisão nova, informe expected_previous_revision obtida da memória; não toca nos arquivos LCF nem concede autorização de escrita.",
            narrative_memory_sync_schema(),
        ));
        tools.push(stateful_tool(
            "narrative_memory_propose",
            "Grava uma proposta narrativa como ai_suggestion vinculada ao projeto/revisão atual. Isso não aprova o conteúdo nem altera arquivos de jogo.",
            narrative_memory_propose_schema(),
        ));
        tools.push(destructive_tool(
            "narrative_memory_decide",
            "Aprova ou rejeita uma sugestão/hipótese somente após confirmação explícita do usuário sobre o registro exibido. O hash esperado faz compare-and-swap; a decisão fica em journal local. Não altera o jogo.",
            narrative_memory_decide_schema(),
        ));
        tools.push(tool(
            "narrative_memory_export",
            "Exporta páginas JSON limitadas da memória do projeto autorizado, incluindo estado e referências. A consulta é somente leitura e nunca inclui registros de outros projetos.",
            narrative_memory_export_schema(),
        ));
        tools.push(destructive_tool(
            "narrative_memory_delete",
            "Exclui um único registro do projeto autorizado após confirmação explícita do usuário, somente se o hash esperado ainda corresponder. Recusa registros referenciados por outros fatos; a exclusão não altera arquivos do jogo.",
            narrative_memory_delete_schema(),
        ));
    }
    if staging_enabled {
        tools.push(stateful_tool(
            "change_set_stage",
            "Valida novamente a proposta e grava na pasta externa um bundle before/after para substituição de diálogo, criação tipada de NPC do zero, renomeação tipada de ator ou criação tipada de um ator em branco. Operações LDB exigem --write-root apontando para a mesma cópia QA descartável marcada e sem symlinks. Verifica o readback e retorna confirmation_context. Não altera o projeto, não aprova, não aplica e não desfaz.",
            change_set_preview_args_schema(),
        ));
    }
    if writing_enabled && staging_enabled {
        tools.push(recovery_tool(
            "change_set_recover",
            if qa_automatic {
                "Reconcilia somente a transação identificada em confirmation_context. No modo QA_AUTOMATIC, valida o registro de autorização de QA e journal, compara hashes/revisão e nunca repete apply/undo."
            } else {
                "Reconcilia somente a transação identificada em confirmation_context, comparando hashes e revisão observados, sem repetir apply/undo. Pode remover somente o temporário dessa transação na raiz da cópia e atualizar seu journal no staging externo. Exige confirmação humana nova e o processo dedicado com --write-root."
            },
            recovery_args_schema(),
        ));
    }
    if writing_enabled && staging_enabled {
        tools.push(stateful_tool(
            "change_set_approve",
            if qa_automatic {
                "Recalcula proposta e ChangeSet no Project Core e grava autorização QA_AUTOMATIC separada de qualquer recibo humano; aceita apenas operações no allowlist QA e hashes do bundle atual. database.actor.create e database.skill.create são tipadas e limitadas a cópia descartável; equipamento inicial precisa passar pelas permissões do ator e classe."
            } else {
                "Recalcula proposta e ChangeSet no Project Core e registra aprovação humana somente se connection_name, canonical_project_root, projeto, revisão, transação, operação e hashes do confirmation_context corresponderem ao startup e bundle. O cliente Codex deve exigir confirmação nova para cada chamada."
            },
            approval_args_schema(),
        ));
        tools.push(destructive_tool(
            "change_set_apply",
            if qa_automatic {
                "Recalcula proposta e ChangeSet e aplica atomicamente uma única transação na cópia descartável após validar o hash de autorização QA_AUTOMATIC; journal, backup e readback continuam obrigatórios."
            } else {
                "Recalcula proposta e ChangeSet, confere novamente todo o confirmation_context e aplica atomicamente uma operação tipada suportada em cópia descartável. Exige confirmação nova do cliente Codex para esta chamada."
            },
            apply_args_schema(qa_automatic),
        ));
        tools.push(destructive_tool(
            "change_set_undo",
            if qa_automatic {
                "Restaura o backup somente se a autorização QA_AUTOMATIC, o confirmation_context, os hashes e a revisão aplicada coincidirem exatamente."
            } else {
                "Restaura o backup somente se o confirmation_context identificar conexão, raiz, transação, operação e hashes aprovados e current_project_revision corresponder à revisão aplicada. Exige confirmação nova do cliente Codex para esta chamada."
            },
            transaction_args_schema(qa_automatic),
        ));
    }
    tools.sort_by(|left, right| left.name.cmp(&right.name));
    tools
}

fn tool(name: &'static str, description: &'static str, schema: Arc<JsonObject>) -> Tool {
    Tool::new(name, description, schema).with_annotations(
        ToolAnnotations::new()
            .read_only(true)
            .destructive(false)
            .open_world(false)
            .idempotent(true),
    )
}

fn stateful_tool(name: &'static str, description: &'static str, schema: Arc<JsonObject>) -> Tool {
    Tool::new(name, description, schema).with_annotations(
        ToolAnnotations::new()
            .read_only(false)
            .destructive(false)
            .open_world(false)
            .idempotent(false),
    )
}

fn recovery_tool(name: &'static str, description: &'static str, schema: Arc<JsonObject>) -> Tool {
    Tool::new(name, description, schema).with_annotations(
        ToolAnnotations::new()
            .read_only(false)
            .destructive(true)
            .open_world(false)
            .idempotent(true),
    )
}

fn destructive_tool(
    name: &'static str,
    description: &'static str,
    schema: Arc<JsonObject>,
) -> Tool {
    Tool::new(name, description, schema).with_annotations(
        ToolAnnotations::new()
            .read_only(false)
            .destructive(true)
            .open_world(false)
            .idempotent(false),
    )
}

#[cfg(test)]
pub(crate) fn dispatch(project: &ProjectSession, name: &str, arguments: Value) -> CallToolResult {
    dispatch_for_mode(project, name, arguments, false)
}

pub(crate) fn dispatch_for_mode(
    project: &ProjectSession,
    name: &str,
    arguments: Value,
    qa_automatic: bool,
) -> CallToolResult {
    if name == "proposal_validate" {
        return match parse::<ProposalArgs>(arguments) {
            Ok(args) => validate_proposal(project, args.proposal),
            Err(message) => error_result("invalid_arguments", &message),
        };
    }
    if name == "change_set_preview" {
        let mut result = match parse::<ChangeSetPreviewArgs>(arguments) {
            Ok(args) => preview_change_set(project, args),
            Err(message) => error_result("invalid_arguments", &message),
        };
        if qa_automatic
            && result.is_error != Some(true)
            && let Some(data) = result
                .structured_content
                .as_mut()
                .and_then(Value::as_object_mut)
                .and_then(|response| response.get_mut("data"))
                .and_then(Value::as_object_mut)
        {
            data.insert("authorization_mode".to_owned(), json!("qa_automatic"));
            data.insert("human_approval_required".to_owned(), json!(false));
            data.insert("human_approval_recorded".to_owned(), json!(false));
        }
        return result;
    }
    if name == "npc_candidate_plan" {
        return inspect::plan_npc_candidate(project, arguments);
    }

    let result =
        match name {
            "project_inspect" => parse_empty(arguments).map(|()| project.project_inspect()),
            "map_list" => {
                parse::<PageArgs>(arguments).map(|args| project.map_list(args.offset, args.limit))
            }
            "map_read" => parse::<IdArgs>(arguments).map(|args| project.map_read(args.id)),
            "map_passability" => {
                parse::<MapPassabilityQuery>(arguments).map(|query| project.map_passability(&query))
            }
            "event_read" => parse::<EventArgs>(arguments)
                .map(|args| project.event_read(args.map_id, args.event_id)),
            "actor_list" => {
                parse::<PageArgs>(arguments).map(|args| project.actor_list(args.offset, args.limit))
            }
            "actor_read" => parse::<IdArgs>(arguments).map(|args| project.actor_read(args.id)),
            "database_catalog_list" => parse::<DatabaseCatalogArgs>(arguments)
                .map(|args| project.database_catalog_list(&args.category, args.offset, args.limit)),
            "database_record_read" => parse::<DatabaseRecordArgs>(arguments)
                .map(|args| project.database_record_read(&args.category, args.id)),
            "switch_list" => parse::<PageArgs>(arguments)
                .map(|args| project.switch_list(args.offset, args.limit)),
            "switch_usage" => parse::<SwitchUsageArgs>(arguments)
                .map(|args| project.switch_usage(args.switch_id, args.offset, args.limit)),
            "variable_list" => parse::<PageArgs>(arguments)
                .map(|args| project.variable_list(args.offset, args.limit)),
            "variable_usage" => parse::<VariableUsageArgs>(arguments)
                .map(|args| project.variable_usage(args.variable_id, args.offset, args.limit)),
            "asset_list" => {
                parse::<PageArgs>(arguments).map(|args| project.asset_list(args.offset, args.limit))
            }
            "lcf_audit" => parse::<AuditArgs>(arguments).map(|args| project.lcf_audit(&args.file)),
            "project_validate" => parse_empty(arguments).map(|()| project.project_validate()),
            _ => {
                return error_result(
                    "tool_not_available",
                    "A ferramenta solicitada não está implementada ou não está autorizada.",
                );
            }
        };

    match result {
        Ok(Ok(value)) => success_result(value),
        Ok(Err(error)) => core_error_result(error),
        Err(message) => error_result("invalid_arguments", &message),
    }
}
