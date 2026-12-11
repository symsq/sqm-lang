#!/bin/bash
set -eo pipefail
shopt -s nullglob

clear
TIMEFORMAT="   -> %R s"

CXXFLAGS="-std=c++23 -fno-exceptions -fno-rtti"

mkdir -p out/o out/hash

rm -f out/func_*.cpp

cargo run

for obj in out/o/func_*.cpp.o; do
    base=$(basename "$obj" .o)
    if [ ! -f "out/$base" ]; then
        rm -f "$obj" "out/hash/$base.hash"
    fi
done

NEW_PCH_HASH=$( (echo "$CXXFLAGS"; sort out/includes.h) | sha256sum | awk '{print $1}' )
OLD_PCH_HASH=$(cat out/hash/includes.hash 2>/dev/null || echo "")

if [ "$NEW_PCH_HASH" != "$OLD_PCH_HASH" ] || [ ! -f out/includes.h.gch ]; then
    echo "BUILDING PCH:"
    time g++ $CXXFLAGS -x c++-header out/includes.h -o out/includes.h.gch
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
        export CXXFLAGS
        printf "%s\n" "${CHANGED_FILES[@]}" | xargs -r -P "$(nproc)" -I {} bash -c '
            g++ $CXXFLAGS -include out/includes.h -c "out/$1" -o "out/o/$1.o" && \
            sha256sum "out/$1" | awk "{print \$1}" > "out/hash/$1.hash"
        ' _ {}
    }
fi

echo "LINKING:"
time g++ out/o/*.o -o program

echo "RUNNING:"
time ./program