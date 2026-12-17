# ADR-0002: Ownership e Armazenamento de Recursos no Document IR

- **Estado:** Aprovada
- **Data:** 2026-12-17

## Contexto

O Document IR (`oxdoc-core`) precisa ser manipulado de forma ergonômica em Rust seguro, sem depender de `Rc<RefCell<T>>` ou `Arc<Mutex<T>>`, e sem causar cópias desnecessárias de buffers binários grandes (como imagens PNG/JPEG) ao passar do documento para o motor de layout e backend PDF.

## Problema

Como modelar o ownership dos nós da árvore documental, das referências a estilos e dos buffers de recursos binários (imagens) de forma simples, determinística e segura?

## Decisão

1. **Árvore por valor:** `Document`, `Section`, `Block`, `Paragraph`, `Table`, `List` e `Inline` usam ownership direto por valor (`Vec<T>`, structs e enums), garantindo `Send + Sync` automaticamente e sem mutabilidade interior.
2. **Recursos endereçados por ID:** recursos binários (imagens) são armazenados em `Document::resources` (`Resources`), indexados por um identificador tipado `ResourceId(u64)` gerado monotonicamente. Elementos de conteúdo (`Block::Image`, `Inline::Image`) referenciam apenas o `ResourceId`.
3. **Compartilhamento imutável de bytes:** os bytes de cada `ImageResource` são armazenados em `Arc<[u8]>`, permitindo clonagem O(1) do recurso sem `Mutex`/`RefCell` e evitando duplicação de buffers grandes entre IR, layout e PDF.
4. **Estilos nomeados por ID:** o `Stylesheet` armazena estilos indexados por `StyleId(String)` em um `BTreeMap` (garantindo ordem determinística na iteração e serialização), com resolução imutável que produz tipos resolvidos (`ResolvedTextStyle`, `ResolvedParagraphStyle`) e detecta ciclos de herança.

## Alternativas Consideradas

- **Embutir `Vec<u8>` diretamente em cada `Block::Image`:** rejeitado por duplicar imagens repetidas (ex.: logotipo em cabeçalho ou múltiplas páginas) e encarecer clones.
- **Grafo com índices em arena para todos os blocos:** rejeitado por adicionar complexidade desnecessária à API pública quando a estrutura documental é naturalmente hierárquica.

## Consequências

- **Positivas:** API limpa e idiomática; `Document` é `Send + Sync`; deduplicação natural de imagens por `ResourceId`; resolução de estilos pura e determinística.
- **Negativas:** exige validação de integridade referencial (`Document::validate`) para detectar `ResourceId` ou `StyleId` inexistentes.
