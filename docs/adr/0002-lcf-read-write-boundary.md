# ADR 0002 — Fronteira de leitura e escrita LCF

- **Status:** leitura aceita para evolução; escrita de projeto bloqueada
- **Data:** 2026-12-11
- **Escopo:** R01/R03 do [roadmap](../ROADMAP_RM2K3_AI_STUDIO.md)

## Contexto

O CLI atual usa `lcf2xml` da liblcf 0.8.1 em cópias temporárias privadas e não grava no projeto informado. A próxima etapa precisa de um modelo semântico útil sem prometer preservação de campos binários que não foram verificados.

## APIs encontradas em liblcf 0.8.1

Os headers de `lcf::LDB_Reader`, `LMT_Reader` e `LMU_Reader` expõem `Load`/`LoadXml`, que retornam `std::unique_ptr` para modelos C++; `Save`/`SaveXml` recebem esses modelos e retornam `bool`. Há overloads de caminho e stream. Os readers binários aceitam um nome de encoding; `ReaderUtil` oferece descoberta/conversão de encoding e consulta ao INI. Isso é uma API C++ útil, mas não uma ABI C para o Rust.

Se for criado um wrapper, manter STL, ownership C++ e exceções dentro do lado C++. A fronteira deve usar handles opacos, buffers com tamanho e ownership explícito, códigos de erro e funções de liberação; nenhuma exceção pode atravessar a ABI. A escolha entre esse wrapper e o CLI/XML ainda deve considerar fixture, encoding e os dados desconhecidos.

## Prova de round-trip disponível

Em uma cópia descartável local de projeto de referência, `lcf2xml` converteu LDB, LMT e três LMUs de LCF para XML e de volta para LCF. A segunda leitura produziu a mesma árvore XML canônica para os cinco arquivos. Os hashes dos arquivos LCF de origem permaneceram iguais. Nenhum projeto, título, caminho ou recurso dessa prova foi incluído no repositório.

Essa prova cobre a representação que a liblcf modela nesse conjunto. Ela não é uma prova de igualdade byte a byte, de execução no editor nem de preservação de dados não modelados.

## Limite de dados desconhecidos

Na implementação local 0.8.1, o reader estrutural descarta chunks cujo ID não reconhece. Campos conhecidos pela liblcf que não têm interpretação de domínio podem aparecer como `unknownXX` e são distintos de chunks desconhecidos descartados. Portanto, igualdade XML canônica nesse sample não demonstra round-trip integral de dados desconhecidos. Até cobrir uma fixture real com revisão no editor e teste de comportamento, qualquer escrita LCF deve permanecer desativada.

## Decisão e consequências

- Continuar `inspect` como caminho somente leitura e modelar campos verificados pelo XML/header da liblcf.
- Preservar IDs e códigos numéricos de enums; para comandos de evento, conservar código e payload textual bruto, sem inferir semântica de códigos desconhecidos.
- Não usar a prova atual para liberar `Save`, transações ou edição dos projetos do usuário.
- Gate de escrita: fixture própria, comparação dos campos preserváveis, encoding, dados não reconhecidos, reabertura no RPG Maker e comportamento executado; manter original intacto e validar staging/readback.
