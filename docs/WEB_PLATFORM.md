# Plataforma Web

Restrições a tratar. Itens sem evidência são hipóteses (ver [DECISIONS](DECISIONS.md)).

| Tema | Diretriz |
|------|----------|
| Memória | memória linear WASM não é devolvida ao sistema; evitar picos no carregamento |
| Download | mostrar progresso; medir `.wasm` comprimido; servir com `application/wasm` e Brotli/gzip |
| 1ª interação | tela de entrada com clique: libera áudio e foco |
| Gráficos | backend escolhido na compilação (um build por backend); um build WebGPU não roda sem `navigator.gpu`. Servir dois builds exige detectar `navigator.gpu` e obter adapter antes de escolher (D-03, RL-004) |
| Threads | thread única; threads exigiriam SharedArrayBuffer e headers COOP/COEP (D-04) |
| Aba oculta | `requestAnimationFrame` é suspenso ou reduzido: pausar, limitar delta ao voltar |
| Teclado | capturar apenas com o canvas em foco; soltar teclas em `blur`; não sequestrar atalhos do navegador |
| Gamepad | Gamepad API só expõe o controle após uma ação nele; tratar conexão e reconexão |
| Contexto gráfico | perda de contexto/dispositivo leva a mensagem e opção de recarregar |
| Falhas de boot | navegador sem suporte, rede, MIME errado, falta de memória: mensagem legível, nunca tela preta |
| Áudio | Bevy documenta possível engasgo na web (thread única) |

## Matriz de navegadores
| Navegador | Prioridade | Neste Mac (macOS 27.3) | Testado (RL-002) |
|-----------|-----------|------------------------|------------------|
| Chrome desktop | 1 | 159.0.8154.60 | cena renderizada, console sem erros, WebGL2; WebGPU também (RL-003) |
| Safari desktop | 2 | 27.3 | cena renderizada, console sem erros (informado pelo responsável humano, repetido no build atual); backend não registrado |
| Firefox desktop | 2 | não instalado | não testado |
| Edge / Windows / Linux | 3 | sem ambiente | não testado |

"Testado" significa o boot da cena 3D. FPS, frame time e memória linear medidos só no Chrome, nos dois backends ([RL-003](benchmarks/2026-12-17-webgl2-vs-webgpu.md)); Safari na RL-003 pendente. Entrada e áudio não medidos.

## Limitações conhecidas
- **Benchmark (`?bench`):** canvas fixo em 1280×720 CSS e resultado JSON no rodapé. A medição em Rust (`src/bench.rs`) roda em todo build; remover ou tornar feature opcional na RL-004.
- **WebGPU no Chrome:** `AdapterInfo` sem nome do dispositivo; usar `GPUAdapter.info` (`vendor`, `architecture`).
- **Sombra diverge entre backends** (borda suave no WebGL2, dura no WebGPU); causa não investigada.
- **Sem WebGL2 a página fica em "Carregando…"**, sem mensagem: o renderizador entra em pânico depois que `init()` já resolveu, fora do `try/catch` de `web/index.html`. Reproduzido em Chromium com WebGL2 desativado. Contraria a linha "Falhas de boot"; correção prevista na RL-004.
