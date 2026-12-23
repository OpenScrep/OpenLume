#!/usr/bin/env python3
"""Preenche os modelos de marketing/ e falha se sobrar {{marcador}}."""

import os
import pathlib
import re
import sys

MODELOS = ("release-notes.md", "anuncio.md")
SEM_MUDANCAS = "- Manutenção interna, sem mudanças visíveis."


def main() -> None:
    changes_file, out_dir = map(pathlib.Path, sys.argv[1:3])
    changes = changes_file.read_text(encoding="utf-8").strip()
    values = {
        "version": os.environ["VERSION"],
        "date": os.environ["DATE"],
        "changes": changes or SEM_MUDANCAS,
    }
    if not values["version"] or not values["date"]:
        sys.exit("VERSION e DATE são obrigatórios")

    out_dir.mkdir(parents=True, exist_ok=True)
    for name in MODELOS:
        text = pathlib.Path("marketing", name).read_text(encoding="utf-8")
        unknown = set(re.findall(r"\{\{(.*?)\}\}", text)) - values.keys()
        if unknown:
            sys.exit(f"{name}: marcadores sem valor: {sorted(unknown)}")
        # Uma única passada: o texto dos commits não é reinterpretado.
        text = re.sub(r"\{\{(.*?)\}\}", lambda m: values[m.group(1)], text)
        (out_dir / name).write_text(text, encoding="utf-8")


if __name__ == "__main__":
    main()
