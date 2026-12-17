# Estratégia PWA

PWA é distribuição e integração, não engine. Instalar é opcional; o jogo funciona pela URL.

## Componentes
- **Manifest:** `name`, `short_name`, `start_url`, `display: fullscreen` com fallback `standalone`, `orientation: landscape`, ícones 192 e 512 (+ maskable).
- **HTTPS** obrigatório para Service Worker (localhost é exceção no desenvolvimento).
- **Service Worker** próprio e pequeno; avaliar biblioteca só se crescer (D-09).

## Cache (proposta)
| Recurso | Estratégia |
|---------|-----------|
| `index.html`, manifest de versão | network-first |
| `.wasm`, JS, assets com hash no nome | cache-first, imutáveis |
| assets de pista | sob demanda |

Não usar `web_asset_cache` do Bevy como cache da web: a documentação diz que ele não invalida entradas.

## Atualização
Build tem um ID de versão. Nova versão baixa em segundo plano e ativa quando o jogador aceitar ou no próximo boot; **nunca** no meio de uma corrida. JS, WASM e assets de versões diferentes não podem se misturar.

## Offline
**Não prometido.** Meta inicial: instalar e abrir o shell. Jogar offline só depois de validar que todos os recursos necessários cabem e permanecem no cache (quota e despejo variam por navegador).

## Instalação
Chrome oferece instalação pelo navegador; Safari usa "Adicionar ao Dock". Comportamento a validar em RL-011.
