# Matriz de Compatibilidade

Este documento reflete o **estado real** de suporte do `quildoc`. Funcionalidades ainda não implementadas estão marcadas explicitamente como pendentes.

## Plataformas

| Target | Estado | Observações |
|---|---|---|
| `x86_64-pc-windows-msvc` | Validado | Ambiente local de desenvolvimento |
| `x86_64-unknown-linux-gnu` | Configurado no CI | Validação automática via GitHub Actions |
| `aarch64-apple-darwin` / `x86_64-apple-darwin` | Configurado no CI | Validação automática via GitHub Actions |
| `wasm32-unknown-unknown` | Configurado no CI (`quildoc-ir`) | `quildoc-ir` e `quildoc-ooxml` não possuem dependências C/nativas |

## Formatos e Módulos

| Módulo / Feature | Estado Atual | Escopo Entregue |
|---|---|---|
| `quildoc-ir` (Document IR) | **Implementado (`v0.1`)** | IR, unidades `Pt`, estilos/herança, recursos (`Arc<[u8]>`), diagnósticos, erros, `replace_text`, `validate`, contratos de I/O |
| `docx` leitura (`quildoc-ooxml`) | **Implementado (`v0.2`)** | Leitura segura de ZIP/OPC (`SecurityLimits`), `[Content_Types].xml`, `.rels`, metadados (`core.xml`), estilos (`styles.xml`), listas (`numbering.xml`), parágrafos, runs, formatação, links externos, tabelas (`tblHeader`, `gridSpan`, `vMerge`), imagens PNG/JPEG, cabeçalhos/rodapés, `sectPr` e diagnósticos |
| `docx` escrita (`quildoc-ooxml`) | **Implementado (`v0.3`)** | `DocxWriter` (`write_to_bytes`, `write_seek`, `DocumentWriter::write`) gerando `[Content_Types].xml`, `.rels`, `core.xml`, `styles.xml`, `numbering.xml`, `document.xml`, cabeçalhos/rodapés, tabelas (`tblHeader`, `gridSpan`, `vMerge`), listas, links e mídia PNG/JPEG |
| `xlsx` (`quildoc-ooxml`) | **Implementado (`v0.3`)** | `XlsxWorkbook` e `XlsxStreamReader` (abas, estado, shared/inline strings, números, booleanos, datas 1900/1904, erros, células mescladas, valores em cache de fórmulas + `FormulaUncached`, streaming de linhas) |
| `pdf` (`quildoc-layout`, `quildoc-pdf`) | **Implementado (`v0.4`–`v0.5`)** | `FontRegistry` (`ttf-parser` + Standard 14 fallback), `LayoutEngine` (quebra de linha, paginação, cabeçalhos/rodapés com `{{PAGE}}`/`{{PAGES}}`, listas, tabelas multipágina com repetição de cabeçalho), `PdfRenderer` (PDF 1.7, fontes Type1/Type0 TrueType, PNG com alpha `/SMask`, JPEG `DCTDecode`, links URI clicáveis, metadados) |

## Recursos Fora do Escopo da v1.0.0

Macros VBA, SmartArt/WordArt/OLE, comentários/track changes, OMML completo, recálculo de fórmulas Excel, conversão PDF -> DOCX, formatos binários legados DOC/XLS, GUI e execução de ferramentas externas (LibreOffice/MS Office).
