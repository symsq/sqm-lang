#!/bin/bash
set -eo pipefail
shopt -s nullglob

clear
TIMEFORMAT="   -> %R s"

mkdir -p out/o out/hash

# 1. Usuwamy stare wygenerowane .cpp PRZED uruchomieniem Rusta,
# ale ZOSTAWIAMY out/o/ oraz out/hash/ na potrzeby inkrementalnej kompilacji
rm -f out/func_*.cpp

cargo run

# 2. Sprzątamy osierocone .o i .hash (dla funkcji, których Rust już nie wygenerował)
for obj in out/o/func_*.cpp.o; do
    base=$(basename "$obj" .o) # wyciąga np. "func_stara.cpp"
    if [ ! -f "out/$base" ]; then
        rm -f "$obj" "out/hash/$base.hash"
    fi
done

NEW_PCH_HASH=$(sort out/includes.h | sha256sum | awk '{print $1}')
OLD_PCH_HASH=$(cat out/hash/includes.hash 2>/dev/null || echo "")

if [ "$NEW_PCH_HASH" != "$OLD_PCH_HASH" ] || [ ! -f out/includes.h.gch ]; then
    echo "BUILDING PCH:"
    time g++ -std=c++23 -x c++-header out/includes.h -o out/includes.h.gch
    echo "$NEW_PCH_HASH" > out/hash/includes.hash
    rm -f out/o/*.o out/hash/func_*.hash
fi

echo "COMPILING:"
CHANGED_FILES=()
for f in out/func_*.cpp; do
    base=$(basename "$f")
    NEW_HASH=$(sha256sum "$f" | awk '{print $1}')
    OLD_HASH=$(cat "out/hash/$base.hash" 2>/dev/null || echo "")
    if [ "$NEW_HASH" != "$OLD_HASH" ] || [ ! -f "out/o/$base.o" ]; then
        CHANGED_FILES+=("$base")
    fi
done

if [ ${#CHANGED_FILES[@]} -gt 0 ]; then
    echo "compiling: ${CHANGED_FILES[*]}"
    time {
        printf "%s\n" "${CHANGED_FILES[@]}" | xargs -r -P "$(nproc)" -I {} bash -c '
            g++ -std=c++23 -include out/includes.h -c "out/$1" -o "out/o/$1.o" && \
            sha256sum "out/$1" | awk "{print \$1}" > "out/hash/$1.hash"
        ' _ {}
    }
fi

echo "LINKING:"
time g++ out/o/*.o -o program

echo "RUNNING:"
time ./program