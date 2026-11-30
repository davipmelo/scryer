# Scryer

Mostra o que está ocupando espaço em um disco ou pasta, em **listas**: uma árvore de pastas ordenada por tamanho, os maiores arquivos e o espaço por tipo de arquivo. Para **Windows** e **macOS**. Inspirado no TreeSize e no GrandPerspective.

**Baixar:** [última versão em Releases](https://github.com/davipmelo/scryer/releases/latest) (instalador `.exe` para Windows, `.dmg` para Mac).

## Funções

- **Discos e pastas:** a tela inicial lista os discos (internos e externos) com o espaço livre. Também dá para escolher qualquer pasta ou arrastá-la para a janela.
- **Árvore:** pastas e arquivos com tamanho, % da pasta pai, nº de arquivos e última modificação. Ordena clicando no cabeçalho. **Níveis** de 1 a 5 ou **Tudo** abrem a árvore até a profundidade escolhida.
- **Maiores arquivos:** os 1.000 maiores arquivos de toda a pasta varrida, com a pasta onde cada um está.
- **Tipos:** espaço por extensão (`.mp4`, `.cr3`, `.pak`…). Clicar em um tipo mostra os maiores arquivos dele.
- **Ações:** mostrar no Finder / Explorer, abrir, copiar o caminho, mostrar na árvore e mover para a Lixeira (nunca apaga direto). Botão direito em qualquer linha.
- **Tamanho real:** mostra o espaço que cada arquivo ocupa de verdade no disco. Hard links não contam duas vezes, arquivos só na nuvem (iCloud / OneDrive) contam 0 e atalhos não são seguidos.
- **Rápido:** a varredura usa todos os núcleos do processador. A lista só desenha as linhas visíveis, então aguenta milhões de arquivos.
- Teclado: setas navegam e abrem / fecham pastas, Enter abre / fecha, ⌘⌫ (Mac) ou Delete (Windows) manda para a Lixeira, ⌘O / Ctrl+O escolhe outra pasta, ⌘R / Ctrl+R varre de novo.
- Tema claro e escuro, seguindo o sistema.

## Primeira vez no Mac

O app não é assinado com uma conta paga da Apple. Na primeira vez em que você abrir, o macOS vai bloquear. Para liberar: **Ajustes do Sistema → Privacidade e Segurança**, role até o aviso sobre o Scryer e clique em **Abrir Mesmo Assim**.

Para o Scryer conseguir ler todas as pastas (Mail, Fotos, pastas de outros apps), ative-o em **Ajustes do Sistema → Privacidade e Segurança → Acesso Total ao Disco**.

## Desenvolvimento

Rust + Tauri 2 + Svelte 5. `npm install` e depois `npm run tauri dev` compila e abre o app. Notas técnicas em [`docs/DESENVOLVIMENTO.md`](docs/DESENVOLVIMENTO.md) e notas de cada versão em [`docs/releases`](docs/releases).
