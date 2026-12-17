# Pipeline de assets

`generated/` (conceitos) → `source/` (.blend) → `processed/` (.glb otimizado) → `approved/` (vai ao build)

## Convenções
- GLB/glTF 2.0; 1 unidade = 1 m; Y para cima no export; nomes `snake_case`.
- Carro: corpo e quatro rodas em nós separados, pivô da roda no eixo.
- Malhas de colisão simples, separadas das visuais.

## Critérios para `approved/`
- [ ] Origem e licença registradas
- [ ] Escala, eixos e nomes corretos
- [ ] Dentro dos orçamentos da [ART_BIBLE](ART_BIBLE.md)
- [ ] Carrega no runtime web sem erro
- [ ] Revisado por quem não produziu

## A validar (D-12)
Compressão de textura (KTX2/Basis) e de geometria (meshopt/Draco): suporte na versão do Bevy e custo do decodificador no `.wasm`. Blender não está instalado. Arquivos binários grandes: decidir Git LFS antes do primeiro (D-20).
