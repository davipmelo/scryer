# Scryer

Mostra o que está ocupando espaço em um disco ou pasta, em **listas**: uma árvore de pastas ordenada por tamanho, os maiores arquivos e o espaço por tipo de arquivo. Para **Windows** e **macOS**. Inspirado no TreeSize e no GrandPerspective.

**Baixar:** [última versão em Releases](https://github.com/davipmelo/scryer/releases/latest) (instalador `.exe` para Windows, `.dmg` para Mac).

## Funções

- **Discos e pastas:** a tela inicial lista os discos (internos e externos) com o espaço livre. Também dá para escolher qualquer pasta ou arrastá-la para a janela.
- **Árvore:** pastas e arquivos com tamanho, % da pasta pai, nº de arquivos e última modificação. Ordena clicando no cabeçalho. **Níveis** de 1 a 5 ou **Tudo** abrem a árvore até a profundidade escolhida.
- **Maiores arquivos:** os 1.000 maiores arquivos de toda a pasta varrida, com a pasta onde cada um está.
- **Tipos:** espaço por extensão (`.mp4`, `.cr3`, `.pak`…). Clique duplo em um tipo mostra os maiores arquivos dele; selecionar vários soma o espaço deles.
- **Só leitura:** o Scryer nunca cria, altera ou apaga arquivos. Ações: mostrar no Finder / Explorer, abrir, copiar o(s) caminho(s) e mostrar na árvore (botão direito em qualquer linha).
- **Seleção múltipla:** ⌘ / Ctrl + clique, Shift + clique, Shift + setas e ⌘A / Ctrl+A. A **barra de baixo** mostra os dados do que está selecionado: espaço ocupado, % da pasta, do total e do disco, arquivos, subpastas, datas e tags. Itens que estão dentro de outra pasta selecionada não contam duas vezes.
- **Tags do Finder (Mac):** as pastas aparecem com a cor da tag e as bolinhas de cada tag, como no Finder.
- **Tamanho real:** mostra o espaço que cada arquivo ocupa de verdade no disco. Hard links não contam duas vezes, arquivos só na nuvem (iCloud / OneDrive) contam 0 e atalhos não são seguidos.
- **Rápido:** a varredura usa todos os núcleos do processador. A lista só desenha as linhas visíveis, então aguenta milhões de arquivos.
- Teclado: setas navegam e abrem / fecham pastas, Enter abre / fecha, ⌘O / Ctrl+O escolhe outra pasta, ⌘R / Ctrl+R varre de novo.
- Visual escuro, grafite com destaques em âmbar.

## Primeira vez no Mac

O app não é assinado com uma conta paga da Apple. Na primeira vez em que você abrir, o macOS vai bloquear. Para liberar: **Ajustes do Sistema → Privacidade e Segurança**, role até o aviso sobre o Scryer e clique em **Abrir Mesmo Assim**.

Na primeira abertura, o Scryer pede o **Acesso Total ao Disco** (Ajustes do Sistema → Privacidade e Segurança → Acesso Total ao Disco). Liberando uma vez, ele lê qualquer pasta e disco sem ficar pedindo permissões, inclusive nas versões seguintes.

## Desenvolvimento

Rust + Tauri 2 + Svelte 5. `npm install` e depois `npm run tauri dev` compila e abre o app. Notas técnicas em [`docs/DESENVOLVIMENTO.md`](docs/DESENVOLVIMENTO.md) e notas de cada versão em [`docs/releases`](docs/releases).
