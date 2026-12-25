#!/bin/bash
# hand.sh click X Y | digit N | hold KEY | shot FILE: input through the outer sway, or through GNOME Shell.
if [ $KIND = gnome ]; then case $1 in click) gn click $2 $3;; digit) gn keys KEY_$2 2>/dev/null; gn keys $2;; hold) (gn hold $2; sleep 2.2; gn release $2) & sleep 0.5;; shot) gn shot $2;; esac; exit; fi
if [ $KIND = kde ]; then case $1 in hold) (khand7 hold 2200 &); sleep 0.5;; *) khand7 "$@";; esac; exit; fi
[ "$HOW" = drm ] || export WAYLAND_DISPLAY=${OUTER:-wayland-1}; F=$T/pointer
[ -p $F ] || { (pointerd $F >$T/pointer.log 2>&1 &); sleep 1.5; }
case $1 in
move) printf 'move %s %s\nmove %s %s\n' $(($2 + 1)) $3 $2 $3 > $F; sleep 0.4;;
click) printf 'move %s %s\nmove %s %s\ndown\nup\n' $(($2 + 1)) $3 $2 $3 > $F; sleep 0.4;;
digit) A=(); for k in q w e r t y u i o; do [ ${#A[@]} -ge $(($2 * 2)) ] && break; A+=(-p $k); done; wtype -s 200 "${A[@]}" -s 50 -k $2 -s 200;;
hold) [ "$HOW" = drm ] && { (wtype -M ctrl -s 2200 -m ctrl >/dev/null 2>&1 &); sleep 0.7; exit; }; A=(); for k in a b c d e f g h i j k l m n o p q r s t u v w x y z 1 2; do A+=(-p $k); done; (wtype "${A[@]}" -P Control_L -s 2200 -p Control_L >/dev/null 2>&1 &); sleep 0.7;;
shot) grim $2;;
esac
