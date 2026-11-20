#!/bin/sh
# Checks the tools CodeArena needs: a JDK 17+ (javac and java) and
# Node.js 22.18+ (23.x from 23.6), which runs TypeScript without compiling.
# Usage: check.sh [java|node|all]   Exit: 0 ready, 1 something missing.
# Only shell built-ins are used, so it works with a minimal PATH.

target=${1:-all}
status=0

is_number() {
    case $1 in
        '' | *[!0-9]*) return 1 ;;
        *) return 0 ;;
    esac
}

check_java() {
    javac_path=$(command -v javac)
    if [ -z "$javac_path" ] || [ -z "$(command -v java)" ]; then
        printf '✗ Java: no se encontró un JDK (se necesita Java 17 o superior).\n'
        return 1
    fi
    out=$(javac -version 2>&1)
    case $out in
        *'javac '*) version=${out#*javac } ;;
        *) version='' ;;
    esac
    version=${version%%[!0-9._]*}
    major=${version%%[._]*}
    if [ "$major" = 1 ]; then
        rest=${version#1.}
        major=${rest%%[._]*}
    fi
    if ! is_number "$major"; then
        printf '✗ Java: no se pudo leer la versión de %s (se necesita 17 o superior).\n' "$javac_path"
        return 1
    fi
    if [ "$major" -lt 17 ]; then
        printf '✗ Java %s: se necesita 17 o superior (%s).\n' "$major" "$javac_path"
        return 1
    fi
    printf '✓ Java %s (%s)\n' "$major" "$javac_path"
}

check_node() {
    node_path=$(command -v node)
    if [ -z "$node_path" ]; then
        printf '✗ Node.js: no se encontró (se necesita 22.18 o superior).\n'
        return 1
    fi
    version=$(node --version 2>/dev/null)
    version=${version#v}
    major=${version%%.*}
    rest=${version#*.}
    minor=${rest%%.*}
    ok=0
    if is_number "$major" && is_number "$minor"; then
        if [ "$major" -gt 23 ]; then ok=1; fi
        if [ "$major" -eq 23 ] && [ "$minor" -ge 6 ]; then ok=1; fi
        if [ "$major" -eq 22 ] && [ "$minor" -ge 18 ]; then ok=1; fi
    fi
    if [ "$ok" -ne 1 ]; then
        printf '✗ Node.js %s: se necesita 22.18 o superior (%s).\n' "$version" "$node_path"
        return 1
    fi
    printf '✓ Node.js %s (%s)\n' "$version" "$node_path"
}

case $target in
    java) check_java || status=1 ;;
    node) check_node || status=1 ;;
    all)
        check_java || status=1
        check_node || status=1
        ;;
    *)
        printf 'Uso: check.sh [java|node|all]\n'
        exit 1
        ;;
esac
exit $status
