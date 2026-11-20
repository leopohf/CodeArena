#!/bin/sh
# Installs what CodeArena needs and is missing, then checks again.
# Usage: install.sh [java|node|all]
# Exit: 0 ready, 1 something failed, 2 no supported package manager.
# Every command is printed before it runs. CODEARENA_DRY_RUN=1 only prints.
# CODEARENA_OS overrides `uname -s` (tests).

target=${1:-all}
dir=${0%/*}
[ "$dir" = "$0" ] && dir=.

case $target in
    java | node | all) ;;
    *)
        printf 'Uso: install.sh [java|node|all]\n'
        exit 1
        ;;
esac

run() {
    printf '+ %s\n' "$1"
    if [ -z "$CODEARENA_DRY_RUN" ]; then
        sh -c "$1" || {
            printf '\nEl comando falló. Revisa el mensaje de arriba.\n'
            exit 1
        }
    fi
}

# True when `tool` is requested and not ready yet.
needs() {
    case $target in
        all | "$1") ;;
        *) return 1 ;;
    esac
    if /bin/sh "$dir/check.sh" "$1" >/dev/null 2>&1; then
        printf '✓ %s ya está listo.\n' "$2"
        return 1
    fi
    return 0
}

manual_help() {
    printf 'También puedes instalarlos a mano:\n'
    printf '  Java (JDK 17 o superior): https://adoptium.net\n'
    printf '  Node.js (22.18 o superior): https://nodejs.org\n'
}

os=${CODEARENA_OS:-$(uname -s)}
need_java=0
need_node=0
needs java Java && need_java=1
needs node Node.js && need_node=1

if [ "$need_java" -eq 1 ] || [ "$need_node" -eq 1 ]; then
    case $os in
        Darwin)
            if [ -z "$(command -v brew)" ]; then
                printf 'Homebrew no está instalado y CodeArena no lo instala por ti.\n'
                printf 'Para instalarlo, copia este comando en un terminal:\n'
                printf '  /bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"\n'
                manual_help
                exit 2
            fi
            [ "$need_java" -eq 1 ] && run 'brew install --cask temurin'
            [ "$need_node" -eq 1 ] && run 'brew install node'
            ;;
        Linux)
            if [ -n "$(command -v apt-get)" ]; then
                [ "$need_java" -eq 1 ] && run 'sudo apt-get update && sudo apt-get install -y default-jdk'
                [ "$need_node" -eq 1 ] && run 'curl -fsSL https://deb.nodesource.com/setup_lts.x | sudo -E bash - && sudo apt-get install -y nodejs'
            elif [ -n "$(command -v dnf)" ]; then
                [ "$need_java" -eq 1 ] && run 'sudo dnf install -y java-21-openjdk-devel'
                [ "$need_node" -eq 1 ] && run 'sudo dnf install -y nodejs'
            else
                printf 'No se encontró apt-get ni dnf.\n'
                manual_help
                exit 2
            fi
            ;;
        *)
            printf 'Sistema no soportado por este script: %s\n' "$os"
            manual_help
            exit 2
            ;;
    esac
fi

printf '\nComprobación final:\n'
[ -n "$CODEARENA_DRY_RUN" ] && exit 0
/bin/sh "$dir/check.sh" "$target"
