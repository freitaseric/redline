# Plataforma Web

Restrições a tratar. Itens sem evidência são hipóteses (ver [DECISIONS](DECISIONS.md)).

| Tema | Diretriz |
|------|----------|
| Memória | memória linear WASM não é devolvida ao sistema; evitar picos no carregamento |
| Download | mostrar progresso; medir `.wasm` comprimido; servir com `application/wasm` e Brotli/gzip |
| 1ª interação | tela de entrada com clique: libera áudio e foco |
| Gráficos | detectar `navigator.gpu` e obter adapter antes de escolher o build (D-03) |
| Threads | thread única; threads exigiriam SharedArrayBuffer e headers COOP/COEP (D-04) |
| Aba oculta | `requestAnimationFrame` é suspenso ou reduzido: pausar, limitar delta ao voltar |
| Teclado | capturar apenas com o canvas em foco; soltar teclas em `blur`; não sequestrar atalhos do navegador |
| Gamepad | Gamepad API só expõe o controle após uma ação nele; tratar conexão e reconexão |
| Contexto gráfico | perda de contexto/dispositivo leva a mensagem e opção de recarregar |
| Falhas de boot | navegador sem suporte, rede, MIME errado, falta de memória: mensagem legível, nunca tela preta |
| Áudio | Bevy documenta possível engasgo na web (thread única) |

## Matriz de navegadores (proposta, nada testado)
| Navegador | Prioridade | Disponível neste Mac |
|-----------|-----------|----------------------|
| Chrome desktop | 1 | 159.0.8154.60 |
| Safari desktop | 2 | 27.3 |
| Firefox desktop | 2 | não instalado |
| Edge / Windows / Linux | 3 | sem ambiente |
