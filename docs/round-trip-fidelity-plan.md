# Plano de Fidelidade e Round-Trip Real (`Word` / `Excel` / `LibreOffice`)

> **Origem:** feedback técnico da comunidade `r/rust` sobre o desafio central de bibliotecas OOXML: fidelidade real de *round-trip* (`abrir → editar → salvar`) e comparação visual/estrutural contra Microsoft Office e LibreOffice.

---

## 1. Estado Atual (Honesto)

Hoje (`v0.3.0`), o `quildoc` possui:
- **Testes automatizados de round-trip programático** (`Document → DocxWriter → DocxReader → Document` e `Workbook → XlsxWriter → XlsxWorkbook`) cobrindo o subconjunto suportado (parágrafos, estilos, listas, tabelas com `gridSpan`/`vMerge`/shading/bordas/alinhamento vertical, imagens, links, cabeçalhos/rodapés, múltiplas seções Retrato/Paisagem, planilhas multi-aba, datas `1900`/`1904`, fórmulas e células mescladas).
- **Diagnósticos explícitos (`Diagnostics`):** elementos OOXML fora do subconjunto suportado (ex.: SmartArt, formas flutuantes, controle de alterações) geram avisos explícitos em vez de falhas silenciosas.

### O que AINDA falta para fidelidade "99%+ em arquivos reais"
1. **Corpus real de arquivos criados no Word, Excel, LibreOffice e Google Docs** dentro da suíte de testes (`tests/fixtures/real-world/`).
2. **Validação estrutural contra o schema OOXML** e abertura automatizada no LibreOffice (headless no CI) para confirmar que nenhum arquivo salvo gera aviso de "arquivo corrompido / precisa de reparo".
3. **Preservação (*passthrough*) de partes e elementos XML desconhecidos:** quando um `.docx` ou `.xlsx` complexo passa por *round-trip* (ex.: abrir um contrato do Word, substituir `{{CLIENTE}}` e salvar), partes não modeladas no IR (temas, comentários, footnotes, shapes, gráficos, estilos extras) precisam ser preservadas intactas no pacote ZIP de saída, em vez de serem descartadas na reconstrução a partir do IR.
4. **Regressão visual automatizada (pixel diff / SSIM):** comparar a renderização de referência (LibreOffice/Word) com o arquivo após round-trip e com o PDF gerado pelo `quildoc`.

---

## 2. Plano de Implementação (4 Etapas)

### Etapa 1 — Suíte Pública de Round-Trip com Corpus Real (`tests/fixtures/real-world/`)
- Criar um conjunto curado e versionado (livre de dados sensíveis) de documentos reais gerados por:
  - Microsoft Word (contratos, propostas, tabelas mescladas, cabeçalhos/rodapés, listas multinível, imagens);
  - Microsoft Excel (múltiplas abas, fórmulas, datas `1900`/`1904`, strings compartilhadas, células mescladas);
  - LibreOffice Writer & Calc;
  - Google Docs / Google Sheets (exportados para `.docx` e `.xlsx`).
- Documentar a matriz de resultados em `docs/round-trip-report.md` (o que passa 100%, o que passa com diagnóstico e o que ainda é limitação conhecida).

### Etapa 2 — Validação Automatizada com LibreOffice no CI (`.github/workflows/fidelity.yml`)
- Job semanal / por PR (separado do CI principal para não desacelerar builds rápidos) que:
  1. Abre cada fixture real com `quildoc`, realiza uma edição/round-trip e salva o novo `.docx` / `.xlsx`.
  2. Converte o **original** e o **round-tripped** para PDF/PNG usando `soffice --headless --convert-to pdf` + `pdftoppm`.
  3. Verifica:
     - Zero erros de abertura/reparo no LibreOffice;
     - Mesma contagem de páginas;
     - Similaridade visual (SSIM / pixel diff abaixo de limiar configurado) entre o original e o arquivo após round-trip.

### Etapa 3 — Modo *Template / Surgical Patch* (Round-Trip Lossless em DOCX e XLSX)
- Para o caso de uso mais crítico em produção (*abrir um `.docx` complexo criado por designer no Word → preencher `{{variáveis}}`, condicionais e linhas de tabela → salvar mantendo 100% do layout original do Word*):
  - Implementar um modo **`DocxPatcher` / preservação de pacote OPC** que mantém todas as partes originais do ZIP (`theme1.xml`, `settings.xml`, `fontTable.xml`, `comments.xml`, shapes, SmartArt, cabeçalhos avançados) intactas, aplicando apenas as mutações de texto/tabela necessárias no XML alvo!
  - Isso garante **fidelidade ~100% no Word/LibreOffice** mesmo para recursos que ainda não existem no `Document` IR.

### Etapa 4 — Relatório Público de Fidelidade no README
- Expor no `README.md` uma seção dedicada **"Round-Trip & Fidelity Test Suite"** com link direto para a suíte de fixtures, os resultados reais por categoria e como qualquer usuário pode submeter um `.docx`/`.xlsx` problemático como novo caso de teste.
