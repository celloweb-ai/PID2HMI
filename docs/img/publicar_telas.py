"""Gera os SVGs das telas e os adiciona ao repositorio Git.

Uso (a partir de qualquer pasta dentro do repositorio):
    python docs/img/publicar_telas.py              gera, valida, adiciona e faz commit
    python docs/img/publicar_telas.py --dry-run    gera e valida, sem tocar no Git
    python docs/img/publicar_telas.py --push       alem do commit, envia a branch atual

So os arquivos .svg esperados entram no commit; outras alteracoes ficam intactas.
Requer Python 3.8+ e Git no PATH. Sem dependencias externas.
"""
import argparse
import subprocess
import sys
import xml.dom.minidom
from pathlib import Path

ESPERADOS = [
    "01-importar.svg",
    "02-revisar.svg",
    "03-mapear-simbolos.svg",
    "04-exportar.svg",
    "05-relatorio.svg",
]
MENSAGEM = "docs(ux): adicionar mockups SVG das telas do app (dados ficticios)"


def git(*args, cwd, check=True):
    return subprocess.run(["git", *args], cwd=cwd, check=check, capture_output=True, text=True)


def raiz_do_repo(inicio):
    try:
        return Path(git("rev-parse", "--show-toplevel", cwd=inicio).stdout.strip())
    except (subprocess.CalledProcessError, FileNotFoundError):
        sys.exit("Erro: execute dentro de um repositorio Git (e com o Git instalado).")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--dry-run", action="store_true", help="gera e valida, sem usar o Git")
    ap.add_argument("--push", action="store_true", help="envia a branch atual depois do commit")
    ap.add_argument("--message", "-m", default=MENSAGEM, help="mensagem do commit")
    args = ap.parse_args()

    pasta = Path(__file__).resolve().parent
    raiz = raiz_do_repo(pasta)
    gerador = pasta / "gerar_telas.py"
    if not gerador.exists():
        sys.exit(f"Erro: {gerador} nao encontrado.")

    print("Gerando SVGs...")
    r = subprocess.run([sys.executable, str(gerador)], capture_output=True, text=True)
    if r.returncode != 0:
        sys.exit("Erro ao gerar as telas:\n" + r.stderr)

    caminhos = []
    for nome in ESPERADOS:
        arq = pasta / nome
        if not arq.exists() or arq.stat().st_size == 0:
            sys.exit(f"Erro: {nome} nao foi gerado ou esta vazio.")
        try:
            xml.dom.minidom.parse(str(arq))
        except Exception as e:
            sys.exit(f"Erro: {nome} nao e um XML valido ({e}).")
        caminhos.append(arq.relative_to(raiz).as_posix())
        print(f"  ok  {nome}  ({arq.stat().st_size} bytes)")

    if args.dry_run:
        print("Dry-run: nada foi adicionado ao Git.")
        return

    git("add", "--", *caminhos, cwd=raiz)
    if git("diff", "--cached", "--quiet", "--", *caminhos, cwd=raiz, check=False).returncode == 0:
        print("Nada a commitar: os SVGs ja estao iguais aos do repositorio.")
        return

    git("commit", "-m", args.message, "--", *caminhos, cwd=raiz)
    print("Commit criado:", git("rev-parse", "--short", "HEAD", cwd=raiz).stdout.strip())

    if args.push:
        branch = git("rev-parse", "--abbrev-ref", "HEAD", cwd=raiz).stdout.strip()
        p = git("push", "origin", branch, cwd=raiz, check=False)
        if p.returncode != 0:
            sys.exit("Erro no push:\n" + p.stderr)
        print(f"Enviado para origin/{branch}.")
    else:
        print("Commit local. Use --push ou 'git push' para enviar.")


if __name__ == "__main__":
    main()
