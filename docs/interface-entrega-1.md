# Interface, Entrega 1: decisões de desenho

Feita a partir da especificação escrita (`especificacao-interface.md`, critérios de aceite e contribuições do CXO e do CTO) e do logo provisório. Nenhuma captura, arquivo ou código de outros programas de vídeo foi aberto, medido ou usado.

- Item 7.1: opção (a), decidida pelo fundador. Mesma organização da especificação, com cores e logo próprios; DF01 não se aplica.
- Motor e tela em módulos separados (`src/motor/`, `src/tela/`).
- Uma camada toca um clipe; as camadas se somam (antes do lote 2, outra camada substituía). O quadro anterior fica até o primeiro do novo.
- Estado nunca só por cor: no ar tem borda cheia, faixa preenchida e ▶; selecionado tem borda tracejada; erro tem ⚠ e texto.
- Divisão padrão mostra as 3 camadas; a grade ocupa no máximo 55% da altura livre.
- Aviso de erro sobreposto no rodapé, para a grade não mudar de lugar.
- Com a saída aberta, o monitor da janela principal é limitado a cerca de 10 fps para poupar a saída.
- Espaço, Esc e Ctrl+Shift+D são adiados um passo quando vêm do teclado, para funcionar também com o foco na janela de saída.

Ficou para depois: salvar a grade, prévia ao vivo, relógio na barra de status, esconder o ponteiro no Windows, escolher o monitor no Wayland.
