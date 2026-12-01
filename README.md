# pablech-dev

Meu portfólio é um terminal. Você abre o site, recebe um shell, e o
currículo, projetos e contato são commands — não páginas navegáveis.
O backend é Rust (Axum), o frontend é JavaScript enxuto, e os jogos
multiplayer rodam por WebSocket direto do terminal.

## O que tem aqui

- **Site** — Axum com dispatch unificado (`/app/:kind`), statics embutidos
  em compile time, cache policy por tipo de conteúdo e security headers
  desde o primeiro byte.
- **Jogos** — Connect 4 e Battleship em salas reais: seats com token,
  unicast por assento (o Battleship esconde a frota do adversário no
  servidor), rematch votado, seat grace para desconexão acidental e CPU
  com heurística densidade/perseguição — nada de CPU que joga no aleatório.
- **Proteção** — tarpit para scanners (path suspeito prende a conexão por
  60–85s e devolve um phpinfo mentiroso), rate limit por rota e IP
  extraction via Cloudflare header.
- **Docs** — o código inteiro documentado e o deploy **falha** se faltar
  doc: `docs.pablech-dev.com` é gerado por `cargo doc` no próprio deploy.

## Testar os jogos sem o terminal

```bash
# criar sala
curl -X POST https://pablech-dev.com/games/rooms \
  -d '{"game":"connect4","name":"vc","fig":"X","vs_cpu":true}'

# entrar na sala e jogar
curl -X POST https://pablech-dev.com/games/rooms/{room_id}/join \
  -d '{"name":"eu","fig":"O"}'
wss://pablech-dev.com/games/ws/{room_id}
```

Autenticação por seat token, ações `join`/`play`/`rematch`/`chat`/`quit`
com idempotência por `req_id`. O protocolo completo está em
`/app/help_games` e nos [docs da API](https://docs.pablech-dev.com/).

## Stack

Rust · Axum · tokio · WebSocket · rustdoc · JavaScript puro no front.
Sem framework, sem bundler, sem ORM: deploy é `rsync` + systemd num vostro i5 de 4g ram 2012.

## Filosofia

Rede é rede, e quem paga processamento e memória é o server — o cliente
recebe o tabuleiro já desenhado, pronto para imprimir. 

A documentação existe para provar isso.

---

Contato: contato@pablech-dev.com ·
[GitHub](https://github.com/Pablech) ·
[LinkedIn](https://www.linkedin.com/in/pablo-echag%C3%BCe-140318395/)
