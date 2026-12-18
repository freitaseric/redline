# Plataforma Web

Restrições a tratar. Itens sem evidência são hipóteses (ver [DECISIONS](DECISIONS.md)).

| Tema | Diretriz |
|------|----------|
| Memória | memória linear WASM não é devolvida ao sistema; evitar picos no carregamento |
| Download | mostrar progresso; medir `.wasm` comprimido; servir com `application/wasm` e Brotli/gzip |
| 1ª interação | tela de entrada com clique: libera áudio e foco |
| Gráficos | **WebGL2 é o backend único de produção (D-03 ACEITA).** O backend é escolhido na compilação; WebGPU é experimental, fora da produção. Adotá-lo exige funcionar no Chrome e no Safari (hoje falha no Safari 27.3) e ganho em benchmark representativo; `navigator.gpu` presente não garante que funcione |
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
| Safari desktop | 2 | 27.3 | WebGL2: cena renderizada, sem erros, `AdapterInfo` `Apple GPU` (RL-003). **WebGPU: falha** (`Fragment module is invalid`, Bevy encerra, tela preta) |
| Firefox desktop | 2 | não instalado | não testado |
| Edge / Windows / Linux | 3 | sem ambiente | não testado |

"Testado" significa o boot da cena 3D. FPS, frame time e memória linear medidos no Chrome, nos dois backends (1 execução fria + 3 quentes cada), e no Safari só no WebGL2 (1 fria + 1 quente; o protocolo previa 3 quentes); Safari WebGPU sem execução válida ([RL-003](benchmarks/2026-12-17-webgl2-vs-webgpu.md)). Entrada e áudio não medidos.

## Limitações conhecidas
- **Benchmark (`?bench`):** só com `?bench`: canvas fixo em 1280×720 CSS, resultado JSON no rodapé e captura de erros do console. A medição em Rust (`src/bench.rs`) roda em todo build; remover ou tornar feature opcional na RL-004.
- **WebGPU no Chrome:** `AdapterInfo` sem nome do dispositivo; usar `GPUAdapter.info` (`vendor`, `architecture`).
- **WebGPU no Safari 27.3:** adaptador disponível, mas o Bevy 0.20.1 encerra por shader de fragmento inválido; o sinal "Pronto" aparece mesmo assim (dispara antes do encerramento). Detectar `navigator.gpu` não basta para escolher o build.
- **Sombra diverge entre backends** (borda suave no WebGL2, dura no WebGPU); causa não investigada.
- **Sem WebGL2 a página fica em "Carregando…"**, sem mensagem: o renderizador entra em pânico depois que `init()` já resolveu, fora do `try/catch` de `web/index.html`. Reproduzido em Chromium com WebGL2 desativado. Contraria a linha "Falhas de boot"; correção prevista na RL-004.
