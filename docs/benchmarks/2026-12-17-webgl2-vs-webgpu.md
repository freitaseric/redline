# WebGL2 vs WebGPU (RL-003)

Mesma cena da RL-002 (cubo e chão, uma luz direcional com sombra, câmera fixa, tonemapping Reinhard), mesmo Bevy, dois builds. Separação usada: **Medido** (executado e registrado aqui), **Hipótese** (não comprovada), **Proposta** (decisão a cargo do Product Owner).

## Ambiente
| Item | Valor |
|------|-------|
| Código | commit `eb9237a` (branch `task/RL-003-webgl2-vs-webgpu`) |
| Hardware / SO | Apple M5, 16 GB / macOS 27.3 |
| Navegadores | Chrome 159.0.8154.60 (Claude in Chrome); Safari 27.3 (responsável humano) |
| Servidor | `python3 -m http.server` em 127.0.0.1:8080, sem compressão nem `Cache-Control` |
| Página | `http://127.0.0.1:8080/<backend>/?bench` (`&cold` para cache frio) |
| Renderização | canvas fixo 1280×720 CSS, DPR 2 → 2560×1440; vsync (o wgpu na web só apresenta assim) |
| Configurações do navegador | padrão; nenhuma flag experimental alterada |

## Versões
Bevy 0.20.1, wgpu 30.0.2, wasm-bindgen 0.2.130, rustc 1.99.0, wasm-opt (binaryen) 134, Node 26.11.1 (compressão).

## Configurações dos builds
| | WebGL2 | WebGPU |
|---|---|---|
| Comando | `./web/build.sh webgl2` | `./web/build.sh webgpu` |
| Features | padrão (`webgl2` → `bevy/webgl2`) | `--no-default-features --features webgpu` (`bevy/webgpu`) |
| Backend do wgpu | `Backends::GL` | `Backends::BROWSER_WEBGPU` |
| Saída | `dist/webgl2/`, `target/webgl2/` | `dist/webgpu/`, `target/webgpu/` |

Investigado no código instalado: o backend é escolhido **na compilação** (`bevy_render-0.20.1/src/settings.rs:72-82`); com as duas features, WebGPU vence mas o código GL continua no binário, por isso cada build liga uma só. Não há troca em tempo de execução: um build WebGPU não roda sem `navigator.gpu` (README de exemplos do Bevy 0.20.1). O wgpu 30 traz as bindings WebGPU próprias; `--cfg=web_sys_unstable_apis` não é necessário. `RenderAdapterInfo` fica no mundo principal (`settings.rs:197`); perda de dispositivo é logada pelo Bevy como `Caught DeviceLost error` (`error_handler.rs:134`).

## Dependência nova
`termcolor 1.4.1` (Andrew Gallant, `Unlicense OR MIT`, crates.io, SHA-256 do `.crate` `06794f8f…` igual ao `Cargo.lock`), autorizada pelo responsável humano. Entra no `Cargo.lock` porque a feature `webgpu` do wgpu liga a dependência `naga` (`wgsl-out`), cujo `codespan-reporting` tem `termcolor` como dependência opcional. **Medido:** `cargo tree --target all --all-features -i termcolor` não a encontra em nenhum build; impacto no `.wasm`: **0 bytes**. Única mudança no lock: essa entrada e as arestas `wgpu → naga, wasm-bindgen-futures`, `codespan-reporting → serde, termcolor` (13 linhas).

## Metodologia
- Instrumentação Rust (`src/bench.rs`): `Time<Real>::delta` de cada `Update`. Aquecimento de 5 s a partir do primeiro quadro; janela de 30 s; só entram quadros que **começam** depois do aquecimento (um travamento no boot não vaza para a janela). Calcula FPS médio, p50, p95, p99 e máximo (posto mais próximo; teste em `cargo test`).
- Página (`?bench`): tempo até o `init()` resolver, "pronto" (3º `Update`, como na RL-002), fim do download do `.wasm` (Resource Timing), bytes transferidos, memória linear do WASM no fim da janela, erros (`console.error`, `ERROR` do Bevy, `error`, `unhandledrejection`), `webglcontextlost`, `AdapterInfo` do wgpu e `GPUAdapter.info` da página.
- Por navegador e backend: 1 execução com cache frio (`&cold`, `.wasm` com query nova) e 3 com cache quente, depois de uma carga de preparação descartada. Mesma aba, sem outras cargas abertas pela sessão.

## Resultados medidos: Chrome 159

### Tamanho dos artefatos
| | WebGL2 | WebGPU | Diferença |
|---|---|---|---|
| bruto (`cargo`) | 37.251.241 | 34.751.727 | −6,7% |
| `.wasm` final (`wasm-opt -Os`) | 18.436.590 | 16.503.694 | −1.932.896 (−10,5%) |
| gzip 9 | 5.139.553 | 4.376.739 | −14,8% |
| Brotli 11 | 3.220.676 | 2.680.362 | −540.314 (−16,8%) |
| `redline.js` / Brotli | 102.253 / 12.332 | 109.621 / 14.769 | +7.368 / +2.437 |

| SHA-256 | WebGL2 | WebGPU |
|---|---|---|
| `redline_bg.wasm` | `a3645de8d221fc6268cef20b59ea579b0c092e75215262a25ae95c12d227151b` | `ec925b84d0aad4ef29ce935419c8973e4c338b2c88cd3f7116a7a5f02c15e7da` |
| `redline.js` | `b0f579e07b7c97e467e37633162f2cfec9619b899a47e54468369d56a9506b31` | `dd531d60dfa459ed016a48b4e28f60649f686709655f1a41abd30e0291304e2d` |
| `index.html` (das medições) | `11f343079603ef9f729c4a10a6f14263e37f33cec38ed04e28f2b374d6ae0c08` | igual |
| bruto (`cargo`) | `407ee5d7…` | `a3107a7c…` |

Após a revisão independente, `web/index.html` passou a `962249a9dd0469e064881ecf95660026997a1c9424c4936fe8f2a177c9d59fe9` (commit `f5f30e6`, arquivo também reformatado, sem outra mudança de lógica): coleta, interceptação do console e rodapé só com `?bench`, e a sonda de adaptador grava só `vendor`/`architecture` (sem `toJSON`) e tolera `GPUAdapter.info` ausente; nas medições só esses dois campos apareceram. O caminho de medição não mudou. Conferido no Chrome 159 com esse arquivo, numa sessão com DPR 1 (janela em outra tela; **não** comparável à série, só funcional): sem `?bench`, após 40 s, rodapé vazio, `redlineResult` indefinido e `console.error`/`console.log` nativos, nos dois backends; com `?bench`, WebGL2 1799 quadros e WebGPU 1798, `errors: []`, canvas 1280×720.

Rebuild com cache reproduziu o mesmo SHA-256 do WebGL2. Nenhum caminho local nos artefatos (verificação do `build.sh` e busca pelo nome do usuário: 0). Instrumentação: +8.116 bytes no `.wasm` final do WebGL2 em relação à RL-002 (`b43d861b…`, 18.428.474), +2.789 em Brotli.

### Execuções
| Backend | Cache | FPS médio | p50 (ms) | p95 (ms) | p99 (ms) | máx. (ms) | `.wasm` baixado (ms) | `init()` (ms) | pronto (ms) | memória linear (bytes) |
|---|---|---|---|---|---|---|---|---|---|---|
| WebGL2 | frio | 60,00 | 16,7 | 17,9 | 18,4 | 35,0 | 222 | 322 | 528 | 26.607.616 |
| WebGL2 | quente 1 | 60,00 | 16,6 | 17,9 | 18,5 | 19,4 | 81 | 131 | 218 | 26.607.616 |
| WebGL2 | quente 2 | 60,00 | 16,6 | 17,9 | 18,3 | 23,4 | 80 | 126 | 230 | 26.607.616 |
| WebGL2 | quente 3 | 60,00 | 16,7 | 17,8 | 18,5 | 28,9 | 165 | 207 | 343 | 26.607.616 |
| WebGPU | frio | 60,00 | 16,7 | 17,9 | 18,2 | 21,2 | 186 | 267 | 474 | 43.843.584 |
| WebGPU | quente 1 | 60,00 | 16,7 | 18,0 | 18,4 | 21,2 | 63 | 90 | 181 | 43.515.904 |
| WebGPU | quente 2 | 59,97 | 16,7 | 17,9 | 19,4 | 40,6 | 128 | 162 | 253 | 43.515.904 |
| WebGPU | quente 3 | 60,00 | 16,6 | 17,7 | 19,2 | 23,9 | 165 | 200 | 282 | 43.909.120 |

Todas: 1798–1799 quadros na janela, `errors: []`, `contextLost: false`, canvas 2560×1440, DPR 2, aba visível. Cache quente confirmado por `transferSize` 0; frio por `transferSize` ≈ tamanho do `.wasm`. Viewport CSS 1275×831 (uma execução, WebGPU quente 2, em 1275×871; o canvas não mudou).

### Fora da série (observado, não comparável)
- **Primeira carga WebGPU neste perfil do Chrome** (build anterior à correção da janela, `.wasm` `4c39f82c…`): pronto em **5080 ms**; um quadro de **4081 ms** no início entrou na janela. Foi o que motivou excluir quadros iniciados no aquecimento. Hipótese: compilação inicial de shaders/pipelines (não medida). Equivale aos 7607 ms da primeira carga WebGL2 na RL-002.
- WebGPU sem `?bench` no Chrome, depois da série (n=1): pronto em **5734 ms**. Hipótese: o cache de shaders não foi reaproveitado; reforça que o boot do WebGPU com shaders frios é de vários segundos.
- Execuções WebGL2 anteriores à versão final da página (mesmo `.wasm` de antes da correção) deram números da mesma faixa e foram descartadas.

### Adaptador e backend
| | WebGL2 | WebGPU |
|---|---|---|
| `AdapterInfo.backend` | `Gl` | `BrowserWebGpu` |
| `AdapterInfo.name` | `ANGLE (Apple, ANGLE Metal Renderer: Apple M5, Unspecified Version)` | vazio |
| `driver_info` / `device_type` | `WebGL 2.0 (OpenGL ES 3.0 Chromium)` / `IntegratedGpu` | vazio / `Other` |
| `GPUAdapter.info` da página | `vendor: apple`, `architecture: metal-3` (igual nos dois) | |

O Chrome não expõe nome do dispositivo ao WebGPU; identificar a GPU no WebGPU depende de `vendor`/`architecture`.

### Diferenças de recursos e visuais
- WebGL2 desativa, com `WARN`: OIT, BackgroundMotionVectors, SSAO, Atmosphere (sem compute shaders). WebGPU carrega todos, sem `WARN`.
- **Sombra:** borda suave no WebGL2, borda dura no WebGPU ([WebGL2](2026-12-17-webgl2-vs-webgpu-chrome-webgl2.jpg), [WebGPU](2026-12-17-webgl2-vs-webgpu-chrome-webgpu.jpg)). Cubo, chão, cores e câmera iguais a olho. Causa **não investigada**.

## Resultados: Safari 27.3 (executado pelo responsável humano, capturas de tela)
| Backend | Cache | FPS médio | p50 (ms) | p95 (ms) | p99 (ms) | máx. (ms) | `.wasm` baixado (ms) | `init()` (ms) | pronto (ms) | memória linear (bytes) |
|---|---|---|---|---|---|---|---|---|---|---|
| WebGL2 | frio | 60 | 17 | 18 | 18 | 33 | 36 | 167 | 408 | 26.607.616 |
| WebGL2 | quente 1 | 60 | 17 | 18 | 18 | 20 | 69 | 190 | 396 | 26.607.616 |
| WebGPU | — | não carregou: tela preta, sem resultado | | | | | | | | |

- WebGL2: 1799 quadros, `errors: []`, `contextLost: false`, DPR 2; `AdapterInfo`: `Apple GPU`, `WebGL 2.0`, `device_type: Other`. Cache frio confirmado por `transferSize` 18.436.890, quente por 0. Sombra com borda suave, como no Chrome.
- O Safari arredonda `performance.now()` a 1 ms: frame times saem inteiros (16,7 ms vira 17).
- `navigator.gpu` existe e devolve adaptador (`vendor: apple`, `architecture: apple`); o wgpu obtém o adaptador (`AdapterInfo { name: "apple", backend: BrowserWebGpu }`).
- **WebGPU falha no Safari 27.3 padrão.** Console (responsável humano): `ERROR … bevy_render-0.20.1/src/error_handler.rs:139 Caught rendering error: Fragment module is invalid`, seguido de `error_handler.rs:79 Quitting the application due to Validation RenderError`. O Safari rejeita na validação um shader de fragmento que o Chrome aceita; o Bevy encerra o app e o canvas fica preto. Antes do erro: `GPU clustering is supported`, `Some GPU preprocessing are limited on this device`.
- Qual shader é rejeitado: **não identificado** (o log não diz). Hipótese: diferença entre o compilador WGSL do WebKit e o do Chrome diante do WGSL gerado pelo Bevy/naga. Não é corrigível dentro da RL-003 sem alterar dependências.
- A página mostrou "Pronto em 353 ms": o sinal de pronto (3º `Update`) dispara antes de o Bevy encerrar, então **não** prova que algo foi desenhado. O `?bench` não exibe resultado nesse caso (o rodapé fica vazio).
- Execuções com cache quente no Safari: n=1 por WebGL2 (o protocolo previa 3); WebGPU sem execução válida.

## Análise
1. **Compatibilidade:** WebGL2 roda no Chrome 159 e no Safari 27.3. WebGPU roda só no Chrome: no Safari, com `navigator.gpu` e adaptador presentes, o Bevy encerra por shader inválido. Um build WebGPU também falharia onde não houver `navigator.gpu` (não há troca em tempo de execução). Ter `navigator.gpu` **não** garante que o build WebGPU funcione.
2. **Adaptadores:** `navigator.gpu` e adaptador presentes nos dois navegadores. Informação de adaptador mais pobre no WebGPU (vazio no Chrome, `apple` no Safari).
3. **Estabilidade:** Chrome sem erros nem perda de contexto em 8 execuções (240 s medidos); uma execução WebGPU teve máximo de 40,6 ms e a primeira carga WebGPU travou ~4 s. Safari: WebGL2 sem erros (2 execuções); WebGPU encerra no boot.
4. **FPS e frame time:** empate no Chrome; os dois ficam no teto do vsync (60 Hz): p50 16,6–16,7 ms, p95 17,7–18,0 ms. Safari WebGL2 igual (p50 17, p95 18, ms inteiros). **Esta cena não separa os backends em desempenho.**
5. **Memória linear:** WebGPU +17 MB (43,5–43,9 MB vs 26,6 MB). Causa não investigada (hipótese: mais plugins de render ativos).
6. **Carregamento:** cache quente 181–282 ms (WebGPU) vs 218–343 ms (WebGL2); diferença dentro da variação de n=3. Primeira carga com shaders frios: 5,1 s (WebGPU, este perfil) e 7,6 s (WebGL2, RL-002), não comparáveis entre si.
7. **Tamanho:** WebGPU menor: −16,8% em Brotli (−0,54 MB).
8. **Build:** um parâmetro no `build.sh`; dois builds dobram tempo de compilação (do zero: 4 min 01 s WebGL2, 5 min 18 s WebGPU, n=1) e a matriz de testes; servir os dois exige o loader escolher por `navigator.gpu` (RL-004).
9. **Riscos:** WebGPU chamado de experimental pelo Bevy; divergência visual já visível (sombra); recursos só-WebGPU (SSAO, OIT, Atmosphere, compute) tentariam o design a depender dele (D-21); WebGL2 limita esses recursos.

## Limitações
- Cache frio em servidor local **não** representa download real (sem latência nem limite de banda); só garante que o `.wasm` foi baixado de novo. O **cache de shaders do navegador não foi controlado** (não há como limpá-lo pela extensão); por isso "frio" ficou perto de "quente".
- FPS limitado pelo vsync: mede ritmo de apresentação, não custo de GPU. Frame time é o intervalo entre `Update`s do Bevy, não tempo de GPU.
- Memória: só a memória linear do WASM. Memória de GPU e da aba **não** foram medidas nem estimadas.
- n=1 (frio) e n=3 (quente) por combinação; sem intervalo de confiança.
- No `?bench`, "pronto" inclui o `requestAdapter()` da página (nos dois backends): não comparar direto com a RL-002.
- Ordem fixa (WebGL2 antes de WebGPU) na mesma aba; efeitos de ordem não controlados.
- Captura de `ERROR` do Bevy depende do prefixo `%cERROR` no `console.log`; no Safari WebGPU o `?bench` não chega a exibir resultado, então o erro veio do console lido pelo responsável humano.
- Safari: tempos arredondados a 1 ms; n=1 com cache quente (WebGL2).
- Instrumentação no runtime: o sistema de medição roda em todo build (custo de 8 KB); na RL-004, removê-lo ou torná-lo feature opcional.

## Conclusão técnica (medido)
WebGL2 roda nos dois navegadores, sem erros. WebGPU roda no Chrome 159, mas **não** no Safari 27.3 padrão (shader de fragmento rejeitado, app encerrado), mesmo com adaptador disponível. Onde os dois rodam, o frame time é igual (teto do vsync). WebGPU é 0,54 MB menor em Brotli, usa 17 MB a mais de memória linear, expõe menos dados do adaptador e renderiza a sombra diferente. A cena atual não mostra ganho de desempenho do WebGPU.

## Recomendação (proposta, decisão do Product Owner)
Manter **WebGL2 como build único de produção** por enquanto e manter o build WebGPU compilável como experimento (custo: uma feature e um parâmetro no `build.sh`). Pelo critério da D-03 ("dois builds só se WebGPU trouxer ganho medido ou necessário"), não há ganho medido de desempenho; o ganho de tamanho (−17%) não compensa dobrar build e testes, a divergência visual nem a falha no Safari (2º navegador da matriz). Se um dia houver dois builds, o loader não pode escolher só por `navigator.gpu`: o Safari passa nesse teste e falha. Reavaliar com uma cena representativa, a cada upgrade do Bevy (com teste no Safari), ou se um recurso necessário exigir WebGPU (D-21). Vale relatar o erro do Safari ao Bevy/wgpu, depois de isolar o shader (fora do escopo desta tarefa).

## Decisão
D-03 **ACEITA** pelo Product Owner em 2026-12-17: WebGL2 é o backend gráfico único de produção; WebGPU fica experimental, fora do build de produção; adotá-lo exige compatibilidade comprovada no Chrome e no Safari e justificativa em benchmarks representativos. As limitações acima continuam valendo e não foram resolvidas pela decisão. Ver [DECISIONS](../DECISIONS.md).
