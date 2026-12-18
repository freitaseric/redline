# Estratégia PWA

PWA é distribuição e integração, não engine. Instalar é opcional; o jogo funciona pela URL.

## Componentes
- **Manifest:** `name`, `short_name`, `start_url`, `display_override: fullscreen` com fallback `standalone`, `orientation: landscape`, ícones 192 e 512 (+ maskable). Os ícones são provisórios e gerados por `web/icons.py` no build (origem: este repositório), sem binário versionado.
- **HTTPS** obrigatório para Service Worker (localhost é exceção no desenvolvimento).
- **Service Worker** próprio e pequeno; avaliar biblioteca só se crescer (D-09).

## Cache (RL-011)
O build sem extras é a PWA; as variantes `bench` e `telemetry` não têm Service Worker, para não alterar as medições.

`web/build.sh` grava em `sw.js` a versão (hash dos artefatos) e o hash de cada arquivo do build. Um cache por versão e por escopo guarda todos eles, e tudo, inclusive a navegação, sai só desse cache. Substitui a proposta inicial (`index.html` network-first e JS/WASM cache-first), que com nomes fixos carregaria a página nova com JS e WASM antigos. Recurso fora do build vai para a rede. Assets de pista, sob demanda, ficam para quando existirem.

Não usar `web_asset_cache` do Bevy como cache da web: a documentação diz que ele não invalida entradas.

## Atualização
A versão nova baixa em segundo plano, com cada arquivo conferido pelo hash: se o servidor tiver arquivos de outro build, a instalação falha e a versão atual continua. Pronta, ela espera o jogador aceitar no botão ou todas as janelas fecharem (este segundo caminho não foi verificado). Recarregar a página não a ativa. Recarregam só a janela que aceitou e as que ainda estiverem carregando; **nunca** uma no meio de uma corrida. Se a versão instalada falhar ao iniciar, a página com erro também oferece a próxima.

## Offline
**Não prometido.** Testado: com o servidor local parado, o jogo já em cache recarrega e chega a READY no Chrome 159. Jogar offline só depois de validar que todos os recursos necessários cabem e permanecem no cache (quota e despejo variam por navegador).

## Instalação
Chrome oferece instalação pelo navegador; Safari usa "Adicionar ao Dock". Chrome 159 instalou (RL-011); Safari não verificado. [Relatório](benchmarks/2026-12-18-pwa.md).
