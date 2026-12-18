# Plataforma Web

Restrições a tratar. Itens sem evidência são hipóteses (ver [DECISIONS](DECISIONS.md)).

| Tema | Diretriz |
|------|----------|
| Memória | memória linear WASM não é devolvida ao sistema; evitar picos no carregamento |
| Download | medir `.wasm` comprimido; servir com `application/wasm` e Brotli/gzip. Barra de progresso real exige ler o corpo em fluxo e não bate com `Content-Length` comprimido: não implementada (RL-004) |
| 1ª interação | tela de entrada com clique: libera áudio e foco |
| Gráficos | **WebGL2 é o backend único de produção (D-03 ACEITA).** O backend é escolhido na compilação; WebGPU é experimental, fora da produção. Adotá-lo exige funcionar no Chrome e no Safari (hoje falha no Safari 27.3) e ganho em benchmark representativo; `navigator.gpu` presente não garante que funcione |
| Threads | thread única; threads exigiriam SharedArrayBuffer e headers COOP/COEP (D-04) |
| Aba oculta | `requestAnimationFrame` é suspenso ou reduzido: pausar, limitar delta ao voltar |
| Teclado | capturar apenas com o canvas em foco; soltar teclas em `blur`; não sequestrar atalhos do navegador |
| Gamepad | Gamepad API só expõe o controle após uma ação nele; tratar conexão e reconexão; no Safari 27.3 o controle não apareceu numa das duas rodadas ([RL-008](benchmarks/2026-12-18-gamepad.md)) |
| Contexto gráfico | perda de contexto/dispositivo leva a mensagem e opção de recarregar (RL-004: `webglcontextlost` e `RenderErrorHandler`) |
| Falhas de boot | navegador sem suporte, rede, MIME errado, falta de memória: mensagem legível, nunca tela preta. RL-004: loader INITIALIZING → READY/ERROR com READY sinalizado pelo runtime ([relatório](benchmarks/2026-12-17-loader-resiliencia.md)) |
| Áudio | Bevy documenta possível engasgo na web (thread única) |

## Matriz de navegadores
| Navegador | Prioridade | Neste Mac (macOS 27.3) | Testado (RL-002) |
|-----------|-----------|------------------------|------------------|
| Chrome desktop | 1 | 159.0.8154.60 | cena renderizada, console sem erros, WebGL2; WebGPU também (RL-003) |
| Safari desktop | 2 | 27.3 | WebGL2: cena renderizada, sem erros, `AdapterInfo` `Apple GPU` (RL-003); loader INITIALIZING → READY em 1010 ms (RL-004). **WebGPU: falha** (`Fragment module is invalid`, Bevy encerra, tela preta) |
| Firefox desktop | 2 | não instalado | não testado |
| Edge / Windows / Linux | 3 | sem ambiente | não testado |

"Testado" significa o boot da cena 3D. FPS, frame time e memória linear medidos no Chrome, nos dois backends (1 execução fria + 3 quentes cada), e no Safari só no WebGL2 (1 fria + 1 quente; o protocolo previa 3 quentes); Safari WebGPU sem execução válida ([RL-003](benchmarks/2026-12-17-webgl2-vs-webgpu.md)). Entrada e áudio não medidos.

## Limitações conhecidas
- **Telemetria (RL-006, D-24):** `./web/build.sh webgl2 telemetry` (saída `dist/webgl2-telemetry/`, com `bench`: `dist/webgl2-telemetry-bench/`) injeta o painel de `web/telemetry.html`; o build de produção não contém painel, ativação nem `redlineTelemetry` e o script falha se achar `telemetry`. Painel alimentado a 4 Hz por `redlineTelemetry(json)`; contador em `redlineTelemetryStats`.
- **Benchmark (`?bench`):** a medição em Rust (`src/bench.rs`) só existe no build `./web/build.sh webgl2 bench` (feature `bench`, saída `dist/webgl2-bench/`; RL-004). Abra esse build com `?bench`: canvas fixo em 1280×720 CSS, resultado JSON no rodapé e captura de erros do console. No build de produção, `?bench` só fixa o canvas e avisa que a instrumentação não foi compilada. RL-010: o build `bench` traz o painel de `web/bench.html` (canto superior direito, uma linha por segundo via `redlineBenchProgress`) e a exportação do registro obrigatório (`window.redlineBenchRecord()`); protocolo em [PERFORMANCE_BUDGET.md](PERFORMANCE_BUDGET.md#protocolo-de-benchmark-rl-010).
- **PWA (RL-011, D-09):** só o build sem extras tem manifest e Service Worker. Depois da primeira visita, a página sai do cache da versão instalada: um build novo em `dist/webgl2` só aparece ao aceitar "Nova versão pronta: atualizar" (ou, pela especificação, ao fechar todas as janelas). `?cold` busca o `.wasm` na rede com o JS do cache: com uma versão nova já publicada, mistura as duas; é só para medição. Teste do worker: `node web/test/sw.mjs`. [Relatório](benchmarks/2026-12-18-pwa.md)
- **WebGPU no Chrome:** `AdapterInfo` sem nome do dispositivo; usar `GPUAdapter.info` (`vendor`, `architecture`).
- **WebGPU no Safari 27.3:** adaptador disponível, mas o Bevy 0.20.1 encerra por shader de fragmento inválido; na RL-003 o sinal "Pronto" aparecia mesmo assim (dispara antes do encerramento); com o loader da RL-004 o esperado é READY seguido de ERROR `render`, não verificado. Detectar `navigator.gpu` não basta para escolher o build.
- **Sombra diverge entre backends** (borda suave no WebGL2, dura no WebGPU); causa não investigada.
- **Loader (RL-004):** o pânico depois de `init()` (falha histórica da RL-002) agora chega à página por um hook de pânico encadeado; sem WebGL2 a página avisa antes de baixar o `.wasm`. Navegador sem módulos ou sem top-level await recebe "não é compatível" por um script clássico. Não capturável: pânico dentro do próprio hook, download que trava sem erro (sem aviso: o aviso de demora só começa 20 s após `init()`), travas sem exceção depois de `init()` (só o aviso), erro de renderização que o wgpu não reporta. Testado no Chrome 159 (inicialização normal e falhas controladas); Safari 27.3 só na inicialização normal (READY em 1010 ms, responsável humano). Detalhes e casos testados no [relatório](benchmarks/2026-12-17-loader-resiliencia.md).
- **WebGL2 desativado no Chrome** (`--disable-webgl2`): a API continua presente e só o contexto é negado; a página mostra a mensagem de "não foi possível ativar o WebGL2", não a de navegador sem suporte.
