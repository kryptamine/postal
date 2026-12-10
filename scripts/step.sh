# shellcheck shell=bash
# Sourced by the build scripts: one line per step, a tool's chatter shown
# only when it fails.

if [ -t 1 ]; then
	bold=$(printf '\033[1m') dim=$(printf '\033[2m') red=$(printf '\033[31m') reset=$(printf '\033[0m')
else
	bold='' dim='' red='' reset=''
fi

step() {
	printf '%s==> %-9s%s %s\n' "$bold" "$1" "$reset" "$2"
}

note() {
	printf '    %-9s %s%s%s\n' "$1" "$dim" "$2" "$reset"
}

quiet() {
	local out
	if ! out=$("$@" 2>&1); then
		printf '%sfailed:%s %s\n%s\n' "$red" "$reset" "$*" "$out" >&2
		return 1
	fi
}

shown() {
	case $1 in
	"$HOME"/*) printf '~%s' "${1#"$HOME"}" ;;
	*) printf %s "$1" ;;
	esac
}
