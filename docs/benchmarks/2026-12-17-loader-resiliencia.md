# Loader e resiliência da inicialização (RL-004)

Implementação e validação do loader web (estados, sinais do runtime, falhas) e decisão sobre a instrumentação de benchmark. Separação usada: **Medido** (executado e registrado aqui), **Não verificado** (declarado como tal).

## Ambiente
| Item | Valor |
|------|-------|
| Código | commits `d82d5b8` e correções pós-revisão (branch `task/RL-004-web-loader-resilience`, base `ee42f91`) |
| Hardware / SO | Apple M5, 16 GB / macOS 27.3 |
| Navegadores | Chrome 159.0.8154.108 (Claude in Chrome; headless para as flags); Safari 27.3 (responsável humano, verificação adicional após a entrega) |
| Servidor | `python3 -m http.server` em localhost:8080 servindo `dist/`, sem compressão |
| Build | `DIST_DIR=dist/rl004 CARGO_TARGET_DIR=target/rl004 ./web/build.sh webgl2 [bench]` (saída separada para não sobrescrever os artefatos da RL-003) |
| Versões | Bevy 0.20.1, wasm-bindgen 0.2.130, rustc 1.99.0, wasm-opt 134, Node 26.11.1 (Brotli) |

## Comportamento anterior
`web/index.html` tinha um texto fixo "Carregando…" e um `try/catch` em torno de `init()`. O Bevy 0.20.1 usa `EventLoop::spawn_app` no navegador (`bevy_winit-0.20.1/src/state.rs:1044`): `main` retorna e `init()` resolve antes de o renderizador existir. Um pânico na criação do renderizador acontece depois, num callback do laço de eventos; com `panic = "abort"` vira `RuntimeError: unreachable` não capturado. **Medido** no build da RL-003 com a falha `runtime-init` (abaixo): após 8 s a página continua em "Carregando…".

Outro caminho silencioso, achado no código: o `RenderErrorHandler` padrão (`bevy_render-0.20.1/src/error_handler.rs:69-83`) registra o erro e envia `AppExit::error()`, sem pânico nem exceção; o laço simplesmente para. É o que aconteceu no Safari com WebGPU na RL-003.

## Solução
### Máquina de estados (`web/index.html`)
`INITIALIZING → READY | ERROR` e `READY → ERROR`. O primeiro ERROR é final (um pânico gera o aviso do hook e depois o trap; vale o primeiro). **Sem LOADING:** a cena é montada em código, não há etapa de recursos independente para reportar; nenhuma barra de progresso foi simulada.

- INITIALIZING: camada opaca sobre o canvas com spinner (animação CSS) e "Iniciando o REDLINE…". O canvas não é ocultado com `display: none`: com `fit_canvas_to_parent` ele ficaria com tamanho 0.
- READY: só por `redlineReady`, chamado pelo runtime. A camada some e o canvas recebe foco (`tabindex="0"`).
- ERROR: mensagem fixa por tipo de falha e botão "Recarregar". Detalhes técnicos só no console.
- Aviso de demora: 20 s após `init()` resolver sem READY, o texto muda para "A inicialização está demorando mais que o esperado. Aguarde ou recarregue a página." e o botão aparece. **Não é ERROR nem READY**: o estado continua INITIALIZING e um READY posterior ainda é aceito. Cobre travas que não geram nenhum sinal (por exemplo, pedido de adaptador que nunca resolve).

### Comunicação Rust/WASM → JS (`src/web.rs`)
Três funções globais importadas por `wasm-bindgen`, sem dependência nova:

| Sinal | Origem no runtime | Quando |
|-------|-------------------|--------|
| `redlineReady(benchCompilado)` | sistema `report_ready` no `Update` | terceiro `Update`, isto é, depois de dois quadros completos (no WASM o `Update` só roda após o renderizador ficar pronto e não há renderização em pipeline) |
| `redlineFail("panic")` | hook de pânico encadeado depois do `PanicHandlerPlugin` | qualquer pânico Rust; roda antes do trap do `abort`; o hook anterior (`console_error_panic_hook`) continua registrando mensagem e pilha |
| `redlineFail("render")` | `RenderErrorHandler` substituído | erro do wgpu (validação, falta de memória, perda de dispositivo); chama o JS e depois o tratamento padrão do Bevy |

Só uma categoria vai para a página; a mensagem do pânico (com caminhos de fonte) fica no console.

### Captura no JS
| Mecanismo | Classificação |
|-----------|---------------|
| `WebGL2RenderingContext` ausente (antes de baixar o WASM) | `no-webgl2` |
| `getContext("webgl2")` nulo num canvas descartável; motivo de `webglcontextcreationerror` vai ao console; o contexto de teste é liberado com `WEBGL_lose_context` | `webgl2-context` |
| rejeição de `import("./redline.js")` ou de `init()` (rede, 404, MIME, `CompileError`) | `wasm-load` |
| `redlineFail` | `panic` (mensagem "ao iniciar" se ainda em INITIALIZING) ou `render` |
| evento `error` / `unhandledrejection` com `WebAssembly.RuntimeError` | `trap` (trap sem passar pelo hook: falta de memória, estouro de pilha) |
| `webglcontextlost` no `#game` | `context-lost` |

Outros erros globais só são registrados (podem vir de extensões). `webglcontextlost` é final (sem tratar `webglcontextrestored`): o wgpu não reconstrói o estado GL. Navegador sem módulos ES ou sem top-level await: o módulo do loader falha com SyntaxError; um script clássico (ES5) confere no evento `load` se o módulo rodou e, se não, mostra "Este navegador não é compatível com o REDLINE". No ERROR o texto vira `role="alert"` e o foco vai para "Recarregar".

### O que pode e o que não pode ser capturado
- **Pode:** todo pânico Rust que chega ao hook (inclusive dentro de `init()`); erros do wgpu que o Bevy entrega ao `RenderErrorHandler`; traps WASM que escapam para o navegador como exceção não capturada; falhas de download/compilação; perda de contexto WebGL.
- **Não pode, ou não é garantido:** pânico dentro do próprio hook ou do JS chamado por ele; pânico durante `add_plugins(DefaultPlugins)`, antes de o hook ser encadeado (a página não fica presa: o trap rejeita `init()` e aparece como `trap`; não verificado); download que trava sem erro (conexão parada: `init()` não resolve e não há aviso, porque o aviso de demora só começa após `init()`); trap capturado por código de terceiros antes do evento global; travas sem exceção (cobertas só pelo aviso de demora, sem diagnóstico); erros de renderização que o wgpu não reporta (imagem errada sem erro); falhas antes do módulo da página rodar (HTML/JS da página inválidos). `navigator.gpu` não é consultado para nada no build de produção; passar na sonda de WebGL2 não prova que o motor vai iniciar, por isso o caminho de pânico continua necessário.

## Testes de falha
Cópias do build de produção com uma falha cada, geradas por `web/test/faults.sh dist/rl004/webgl2 dist/rl004/faults` (só desenvolvimento; `build.sh` não copia `web/test/`). O `index.html` de produção é idêntico a `web/index.html` (`cmp`). Chrome 159, servidor local, 2026-12-17.

| Caso | Como | Estado / mensagem | Console | Resultado |
|------|------|-------------------|---------|-----------|
| Inicialização normal | `rl004/webgl2/` | READY em 3976 ms (`init()` em 2838 ms); camada oculta, canvas 1275×871 com foco, cena renderizada | `INITIALIZING`, `init() resolvido`, `READY` | **Medido: ok** |
| Sem WebGL2 (API ausente) | script remove `WebGL2RenderingContext` | ERROR `no-webgl2`, "Este navegador não oferece WebGL2…", botão; nenhum `.wasm` baixado | `ERROR no-webgl2` | **Medido: ok** |
| WebGL2 desativado de verdade | Chrome headless `--disable-webgl2` e `--disable-3d-apis` (`--dump-dom`) | ERROR `webgl2-context` | `getContext('webgl2') returned null disabled by enterprise policy or commandline switch` | **Medido: ok.** O Chrome mantém a API e nega o contexto, então a classificação é "não foi possível ativar", não "não oferece" |
| Falha de contexto | `getContext("webgl2")` nulo para todo canvas | ERROR `webgl2-context` | idem, sem motivo | **Medido: ok** |
| Falha do runtime na inicialização | `getContext` nulo só no `#game` (a sonda passa) | ERROR `panic`, "O jogo encontrou um erro ao iniciar." | pânico do Bevy `Failed to create wgpu surface … canvas.getContext() returned null`, `ERROR panic`, `RuntimeError: unreachable`, depois `init() resolvido` | **Medido: ok.** Mesmo caso no build da RL-003: "Carregando…" após 8 s |
| `.wasm` 404 | arquivo removido | ERROR `wasm-load` | `failed to fetch Wasm: 404` | **Medido: ok** |
| `.wasm` corrompido | 4096 bytes | ERROR `wasm-load` | `CompileError … extends past end of the module` | **Medido: ok** |
| JS 404 | `redline.js` removido | ERROR `wasm-load` | `Failed to fetch dynamically imported module` | **Medido: ok** |
| Sem READY | `redlineReady` descartado; espera reduzida a 3 s na cópia | INITIALIZING com aviso de demora e botão | `sem READY 3000 ms após init()` | **Medido: ok** |
| Navegador incompatível (módulo não roda) | erro de sintaxe inserido no módulo da cópia | "Este navegador não é compatível…", sem spinner | `module script did not run (unsupported browser)` | **Medido: ok** no Chrome 159 com o módulo quebrado; navegador antigo real não testado |
| Erro assíncrono após READY | `loseContext()` no contexto do `#game` com o jogo rodando | ERROR `context-lost`, mensagem e botão | `ERROR context-lost (state was READY)` | **Medido: ok** |
| `redlineFail("render")` | — | — | — | **Não verificado:** sem forma de provocar um erro do wgpu no WebGL2 sem código de falha no runtime; ocorre naturalmente no Safari com o build WebGPU (fora da produção) |
| `trap` sem pânico | — | — | — | **Não verificado:** sem forma reproduzível sem código de falha |
| Pânico depois de READY | — | — | — | **Não verificado** pelo mesmo motivo; o caminho é o mesmo hook do caso de inicialização |

**Após a revisão independente** (script clássico de compatibilidade, `role="alert"` e foco em "Recarregar" no ERROR): o novo `web/index.html` foi copiado para `dist/rl004/webgl2*/` (o Rust não mudou; `build.sh` só copia a página) e as cópias com falha foram regeradas. Reexecutados no Chrome 159: normal (READY, foco no canvas), `old-browser`, `runtime-init` (texto com `role="alert"`, foco em "Recarregar"), `no-webgl2`, `wasm-404` e perda de contexto após READY; todos como na tabela. As capturas abaixo são anteriores a essa alteração.

Capturas: [carregando](2026-12-17-loader-chrome-initializing.jpg), [erro](2026-12-17-loader-chrome-error.jpg).

**Safari 27.3:** não executado pelo agente (o Safari não pode ser automatizado aqui). **Verificação adicional informada pelo responsável humano (2026-12-17):** backend WebGL2/`Gl`, adaptador `Apple GPU`, transição INITIALIZING → READY em 1010 ms; avisos de capacidades gráficas opcionais (recursos que o Bevy desativa no WebGL2, como na RL-003) tratados pelo próprio Bevy, sem levar a ERROR. Casos de falha no Safari não foram registrados.

## Instrumentação de benchmark
### O que ficava no build de produção (RL-003, `ee42f91`)
- `src/bench.rs` compilado sempre; sistema `record_frames` no `Update` de todo quadro, com consulta a `Time<Real>` e `RenderAdapterInfo`.
- No primeiro quadro reserva 8192 `f32` (32 KiB) que nunca são liberados; grava um valor por quadro durante 30 s; aos 35 s ordena, formata o JSON, emite `info!` no console e chama `redlineBench`; depois retorna cedo em todo quadro.
- Import `redlineBench` no `.wasm`. Só a página (overlay, captura do console, resultado) dependia de `?bench`.

### Decisão: alternativa B (feature `bench`)
O build padrão exclui a instrumentação; `./web/build.sh webgl2 bench` a inclui (saída `dist/webgl2-bench/`). `?bench` não reintroduz nada: no build de produção a página mostra "Este build não tem a instrumentação de benchmark" (o runtime informa em `redlineReady` se foi compilada). A medição foi mantida, não removida: é a base das próximas comparações (RL-012).

Justificativa: o custo de manter a feature é pequeno (um `cfg` no módulo, no sistema e no import, e um argumento no `build.sh`), enquanto o build de produção deixa de alocar 32 KiB, de rodar um sistema por quadro e de escrever o resultado no console de todo jogador. O ganho em desempenho não é mensurável nesta cena (abaixo); a decisão se apoia em escopo e tamanho, não em frame time.

### Medido
| Build | `.wasm` bruto | `.wasm` Brotli 11 | `redline.js` | `redlineBench` / `"redline bench"` no artefato |
|-------|--------------:|------------------:|-------------:|-----------------------------------------------|
| RL-003 produção (`ee42f91`, reconstruído) | 18.436.590 | 3.220.676 | — | presentes |
| RL-004 produção (padrão) | 18.430.917 | 3.217.880 | 102.265 | **ausentes** (`grep` = 0 no `.js` e no `.wasm`) |
| RL-004 benchmark (`bench`) | 18.439.253 | 3.221.664 | 102.402 | presentes |

- A instrumentação custa 8.336 bytes brutos e 3.784 bytes em Brotli (bench − produção, mesmo código restante).
- Os sinais do loader (hook e handler) somam cerca de 2,7 KB brutos (RL-004 bench − RL-003).
- O build da RL-003 reconstruído a partir de `ee42f91` gerou `redline_bg.wasm` `a3645de8…`, o mesmo hash do relatório da RL-003: o build continua reproduzível.
- Build de benchmark no Chrome 159 com `?bench`: resultado completo, `backend` webgl2, 1790 quadros, 59,71 FPS, p50 16,6 ms, p95 19,9 ms, READY em 930 ms, sem erros, memória linear 26.607.616 bytes. Execução única, só funcional; não substitui o protocolo da RL-003.
- **Não medido:** frame time e memória do build de produção contra o de benchmark. A cena roda no teto do vsync e o custo esperado (um sistema que retorna cedo, 32 KiB) fica abaixo do ruído; não há como medir com confiança nesta cena.

## Hashes (SHA-256)
| Artefato | Produção (`dist/rl004/webgl2/`) | Benchmark (`dist/rl004/webgl2-bench/`) |
|----------|------|-----------|
| `index.html` | `9384e2f7d049e269e343fb40de31095365788ef321475662d54a2a5a47e27d1f` (após a revisão; antes `b42449c4…`) | igual |
| `redline.js` | `6aaa01210b1553e15a9aea7fcc9db0b454af22f96cb76ec3d24d89264e746689` | `16a007ddd8790bff20b342a5e8cf1f7bb9ca00bd021c38261b0cfafa090c22b0` |
| `redline_bg.wasm` | `afe50d302496588034b5f1b02e39f1d2779857d891efaab34352207c55902340` | `9ea4a135fe7cf62058db0b6bd954a4e66d05eef9dbbc4d2bc5f952b942f9a440` |
| bruto (`cargo`) | `ec715cfb…` | `0e78d7d6…` |

## Limitações conhecidas
- Safari 27.3: só a inicialização normal verificada (responsável humano); casos de falha não executados no Safari.
- READY significa "dois quadros completos sem pânico"; um erro de pipeline que apareça depois ainda é comunicado (READY → ERROR), mas a tela de carregamento já terá sumido.
- A classificação `no-webgl2` só ocorre quando a API não existe; navegadores com WebGL2 desativado caem em `webgl2-context` (mensagem cobre os dois casos).
- `web/test/faults.sh` usa `sed -i ''` (macOS).
- Uma execução por caso, um navegador, um hardware.
