[English](compatibility.md) · **Português**

# Matriz de Compatibilidade (`quildoc`)

## Plataformas e Targets no CI

| Target | Estado | Observações |
|---|---|---|
| `x86_64-pc-windows-msvc` | Validado (local + CI) | Suíte completa de testes + CLI + benchmarks |
| `x86_64-unknown-linux-gnu` | Validado (CI) | Testes do workspace, clippy, matriz de features |
| `macos-latest` | Validado (CI) | Testes do workspace |
| `wasm32-unknown-unknown` | Validado no CI (`quildoc-ir`) | Todos os crates são Rust puro sem deps C; use as APIs `*_bytes` em WASM |

## Formatos e Módulos

| Módulo / Feature | Estado | Escopo Implementado |
|---|---|---|
| `quildoc-ir` | Implementado | Document IR, dialeto fluente, unidades `Pt`, herança de estilos em 4 níveis, recursos `Arc<[u8]>`, diagnósticos, `replace_text`, `validate`, `summary()` |
| `docx` leitura e escrita (`quildoc-ooxml`) | Implementado | ZIP/OPC seguro (`SecurityLimits`), round-trip de múltiplas seções (Retrato/Paisagem), metadados, estilos, listas, tabelas (`tblHeader`, `gridSpan`, `vMerge`), imagens PNG/JPEG, links externos, cabeçalhos/rodapés |
| `xlsx` leitura e streaming (`quildoc-ooxml`) | Implementado | `XlsxWorkbook` e `XlsxStreamReader`, estados de abas, strings compartilhadas/inline, números, booleanos, datas 1900/1904, erros, células mescladas, fórmulas com e sem cache |
| `pdf` (`quildoc-layout`, `quildoc-pdf`) | Implementado | `FontRegistry` (`ttf-parser` + fallback Standard 14), quebra de linha (incluindo palavras gigantes), paginação, repetição de cabeçalho de tabela, `{{PAGE}}`/`{{PAGES}}`, PDF 1.7, incorporação TrueType Unicode, PNG com `/SMask`, JPEG (`Gray`/`RGB`/`CMYK`), links URI seguros |

## Fora do Escopo da v0.1

Macros VBA, SmartArt/WordArt/OLE, controle de alterações/comentários, equações OMML completas, recálculo de fórmulas Excel, conversão PDF → DOCX, formatos binários legados `.doc`/`.xls` e executáveis externos.
