# pokebank

Base em Rust para mover Pokémon entre saves de FireRed/LeafGreen e Emerald. É uma biblioteca, sem tela, com uma linha de comando pequena para experimentar. O aplicativo do Knulli, na pasta `app`, usa esta mesma biblioteca.

> **Só foi testada com saves sintéticos**, montados pelos próprios testes. Nenhum save real foi aberto e nenhum jogo leu o resultado ainda. Use cópias até você mesmo confirmar no jogo.

## Rodar

No Mac, instale o Rust pelo site oficial, <https://rustup.rs>. Precisa da versão 1.88 ou mais nova. Dentro desta pasta:

```sh
cargo test
cargo run --example pokebank -- listar copia/FireRed.srm
cargo run --example pokebank -- mover copia/FireRed.srm time:2 copia/Emerald.srm
cargo run --example pokebank -- mover copia/FireRed.srm caixa:3:15 copia/Emerald.srm caixa:1:5
```

Sem a posição de destino, o Pokémon vai para a primeira vaga do PC. O destino é sempre uma caixa.

## Testar com o seu save, sem risco

1. Nos dois jogos, salve pelo **menu do jogo** e feche o emulador.
2. Copie os dois saves para uma pasta no Mac. No Knulli eles ficam em `/userdata/saves`; a subpasta deve ser `gba` e a extensão `.srm`, mas confirme no aparelho. Guarde também uma segunda cópia que ninguém vai tocar.
3. Rode `listar` nas cópias e compare com o jogo: treinador, time, nomes, espécies e caixas. Se algo não bater, pare aqui.
4. Mova **um** Pokémon que não faça falta.
5. Abra as cópias alteradas num emulador. No mGBA do Mac, o save fica ao lado da ROM, com o mesmo nome e extensão `.sav`.
6. No jogo de destino, veja o resumo do Pokémon na caixa, retire, lute, salve, feche e abra de novo. No de origem, confira que ele saiu e que o resto está igual.

**Cuidado com save states.** Um save state guarda também o save daquele momento. Se o emulador carregar um estado antigo ao abrir, a mudança some. Desligue o carregamento automático e entre pelo "Continue" do jogo.

## O que ela recusa

- **Carta (Mail):** o texto fica no save, não no Pokémon. Os jogos também não deixam guardar no PC quem segura carta.
- **Último Pokémon capaz de lutar:** o time não pode ficar só com ovos e desmaiados.
- **Posição ocupada**, Bad Egg ou dados danificados.
- **Save com um dos dois blocos danificado:** salvar de novo no jogo resolve.
- **Arquivo que mudou depois de aberto:** sinal de que o emulador está rodando.
- **Ruby e Sapphire.** Hacks de ROM podem usar outro formato e também não têm suporte.

## O que é bom saber

- **A Pokédex não muda.** O Pokémon chega, mas não é marcado como visto nem capturado.
- **O item vai junto**, menos carta. A numeração dos itens não é conferida.
- **Não conta como troca.** Kadabra, Haunter e outros que evoluem por troca não evoluem, e a amizade não volta ao valor inicial.
- **O jogo não é consultado.** As regras que ele aplica antes de liberar trocas, como a National Dex no FireRed, não são verificadas.
- **Nível, vida e atributos** são calculados pelo jogo quando você tira o Pokémon da caixa.
- **Nomes de espécies de Hoenn** foram escritos sem uma tabela completa para comparar. Um engano mudaria só o nome mostrado, não os dados movidos. O `listar` mostra apelido e espécie juntos, então dá para notar.

## Como o código está dividido

| arquivo | papel |
|---|---|
| `src/pokemon.rs` | os 80 bytes de um Pokémon: decifrar e conferir |
| `src/save.rs` | o arquivo: qual bloco vale, seções, time, caixas, checksums |
| `src/transfer.rs` | as regras para mover |
| `src/file.rs` | disco: backup, gravação e conferência |
| `src/error.rs` | todos os erros, com mensagem em português |
| `examples/pokebank.rs` | a linha de comando |
| `tests/common/mod.rs` | monta os saves sintéticos |

## Decisões principais

**Mover é copiar 80 bytes.** O Pokémon é cifrado com dois números que ele mesmo carrega (a *personality* e o ID do treinador original). A cópia continua válida em qualquer jogo de GBA, sem recifrar. O que precisa ser refeito é o checksum das seções do save.

**Só mudam os bytes necessários.** O arquivo inteiro fica na memória e o que a biblioteca não conhece volta igual para o disco.

**Memória primeiro, disco depois.** `move_pokemon` faz todas as conferências antes de alterar qualquer coisa. `commit_transfer` é quem grava, e ela:

1. confere que os arquivos não mudaram;
2. cria um backup de cada um (`FireRed.srm.<horário>-0.bak`) e lê de volta;
3. grava as versões novas em arquivos temporários e lê de volta;
4. troca o destino e depois a origem, renomeando.

Se faltar energia entre as duas trocas, o Pokémon fica nos dois saves em vez de sumir.

**Sem dependências.** Só a biblioteca padrão, o que facilita compilar para o portátil depois.

## Rust para quem vem do C#

| aqui | em C# |
|---|---|
| `Result<T, Error>` e `?` | exceção, só que aparece na assinatura e não dá para esquecer |
| `Option<T>` | `T?`, mas o compilador obriga a tratar o vazio |
| `enum Slot { Empty, Occupied(Pokemon), Damaged }` | uma classe abstrata com três subclasses e `switch` completo |
| `&Save` e `&mut Save` | referência só de leitura e referência que pode alterar |
| `impl Drop` | `IDisposable`, chamado sozinho no fim do escopo |
| `impl Display` | `ToString()` |

`move_pokemon` recebe dois `&mut Save`. Rust não permite duas referências de alteração para o mesmo objeto, então passar o mesmo save como origem e destino nem compila.

Uma boa ordem de leitura: `src/transfer.rs`, `src/pokemon.rs`, `src/save.rs` e `tests/moving.rs`.

## O que os testes cobrem

O gerador de saves dos testes não usa nada de dentro da biblioteca: refaz a cifra, os checksums e as posições por conta própria. O teste principal compara, byte por byte, o save depois da mudança com um montado já com o Pokémon no lugar certo.

Não há teste para queda de energia no meio da gravação, para falha na segunda troca de arquivo nem para o cartão do portátil.

```sh
cargo test
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

## Fontes do formato

- [Save data structure (Generation III)](https://bulbapedia.bulbagarden.net/wiki/Save_data_structure_(Generation_III))
- [Pokémon data structure (Generation III)](https://bulbapedia.bulbagarden.net/wiki/Pok%C3%A9mon_data_structure_(Generation_III))
- [Pokémon data substructures (Generation III)](https://bulbapedia.bulbagarden.net/wiki/Pok%C3%A9mon_data_substructures_(Generation_III))
- [Character encoding (Generation III)](https://bulbapedia.bulbagarden.net/wiki/Character_encoding_(Generation_III))

Nenhum código do PKHeX nem de outros editores foi usado. Projeto de fã, sem ligação com a Nintendo, e sem ROMs, sprites ou saves incluídos.
