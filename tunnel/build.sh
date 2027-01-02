#!/bin/bash
# Builds posta-tunnel into out/<target>/. Usage: tunnel/build.sh linux|windows|android|android-arm|android-emulator
# The cores are those of OpenVPN and ZeroTier, from their own repositories at a fixed point: they are compiled here, without
# the parts of ZeroTier that aren't free (nonfree/). Needs Go, cmake and, for the target, a C++ compiler: llvm-mingw in the
# PATH for Windows, ANDROID_NDK_HOME for Android. What is compiled stays in $TUNNEL_BUILD and isn't done again.
set -euo pipefail
cd "$(dirname "$0")"; here=$PWD
target=${1:?linux|windows|android|android-arm|android-emulator}
work=${TUNNEL_BUILD:-$here/build}; mkdir -p "$work"; work=$(cd "$work" && pwd)
. ./versions.sh
get() { # folder repository commit
  [ -d "$work/src/$1/.git" ] && [ "$(git -C "$work/src/$1" rev-parse HEAD)" = "$3" ] && return
  rm -rf "$work/src/$1"; mkdir -p "$work/src/$1"; git -C "$work/src/$1" init -q
  git -C "$work/src/$1" fetch -q --depth 1 "https://github.com/$2.git" "$3"; git -C "$work/src/$1" checkout -q FETCH_HEAD
}
get openvpn3 OpenVPN/openvpn3 "$OPENVPN3"; get zerotier zerotier/ZeroTierOne "$ZEROTIER"; get openssl openssl/openssl "$OPENSSL"
get asio chriskohlhoff/asio "$ASIO"
# The changes OpenVPN's core expects in asio, from its own folder.
if [ ! -f "$work/src/asio/patched" ]; then
  for p in "$work"/src/openvpn3/deps/asio/patches/*.patch; do git -C "$work/src/asio" apply "$p"; done; touch "$work/src/asio/patched"
fi
get tap-windows OpenVPN/tap-windows6 "$TAPWINDOWS"; get fmt fmtlib/fmt "$FMT"; get lz4 lz4/lz4 "$LZ4"

jobs=$(nproc); opt="-O2 -fPIC -ffunction-sections -fdata-sections"; defs=""; ldflags="-Wl,--gc-sections"; exe=posta-tunnel
case $target in
  linux) export CC=${CC:-gcc} CXX=${CXX:-g++} AR=ar RANLIB=ranlib GOOS=linux GOARCH=amd64; ssl=linux-x86_64; std="-static-libstdc++ -static-libgcc -lpthread -ldl";;
  windows) h=x86_64-w64-mingw32; export CC=$h-clang CXX=$h-clang++ AR=llvm-ar RANLIB=llvm-ranlib GOOS=windows GOARCH=amd64; ssl=mingw64; exe=posta-tunnel.exe
    opt="-O2 -ffunction-sections -fdata-sections"
    defs="-D_WIN32_WINNT=0x0A00 -DTAP_WIN_COMPONENT_ID=tap0901 -DASIO_DISABLE_LOCAL_SOCKETS -DWIN32_LEAN_AND_MEAN -DNOMINMAX"
    std="-static -lc++ -lunwind -lfwpuclnt -liphlpapi -lwininet -lsetupapi -lrpcrt4 -lwtsapi32 -lwinmm -lole32 -lshell32 -ladvapi32 -lcrypt32 -lws2_32 -lwsock32 -lbcrypt -lshlwapi";;
  android|android-arm|android-emulator)
    b=$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin; export PATH=$b:$PATH ANDROID_NDK_ROOT=$ANDROID_NDK_HOME AR=llvm-ar RANLIB=llvm-ranlib GOOS=android
    if [ $target = android ]; then h=aarch64-linux-android29; ssl=android-arm64; export GOARCH=arm64
    elif [ $target = android-arm ]; then h=armv7a-linux-androideabi29; ssl=android-arm; export GOARCH=arm GOARM=7
    else h=x86_64-linux-android29; ssl=android-x86_64; export GOARCH=amd64; fi
    export CC=$h-clang CXX=$h-clang++; std="-static-libstdc++ -llog"; ldflags="$ldflags -Wl,-z,max-page-size=16384"; exe=libposta-tunnel.so;;
  *) echo "Unknown: $target"; exit 1;;
esac
o=$work/$target; lib=$o/lib; mkdir -p "$lib" "$o/obj"; src=$work/src

if [ ! -f "$lib/libssl.a" ]; then
  rm -rf "$o/openssl"; mkdir "$o/openssl"; cd "$o/openssl"
  api=(); case $target in android*) api=(-D__ANDROID_API__=29);; esac
  # Old profiles use old ciphers: the legacy ones are inside, and OpenVPN's core turns them on only if told to.
  "$src/openssl/Configure" "$ssl" no-shared no-tests no-apps no-docs no-engine no-dso no-module "${api[@]}" > /dev/null
  make -s -j"$jobs" build_libs > /dev/null
  cp libssl.a libcrypto.a "$lib"; cd "$here"
fi
cxx() { "$CXX" -std=c++20 $opt $defs "$@"; }
if [ ! -f "$lib/libparts.a" ]; then
  $CC $opt -c "$src/lz4/lib/lz4.c" -o "$o/obj/lz4.o"
  cxx -I"$src/fmt/include" -c "$src/fmt/src/format.cc" -o "$o/obj/fmt.o"
  $AR rcs "$lib/libparts.a" "$o/obj/lz4.o" "$o/obj/fmt.o"
fi
if [ ! -f "$lib/libztcore.a" ]; then
  rm -rf "$o/obj/zt"; mkdir "$o/obj/zt"
  z=$src/zerotier; zi="-I$z/ext/prometheus-cpp-lite-1.0/core/include -I$z/ext/prometheus-cpp-lite-1.0/simpleapi/include -I$z/ext/prometheus-cpp-lite-1.0/3rdparty/http-client-lite/include -I$z/ext"
  # Its Windows side is made for Microsoft's compiler, which brings these in by itself.
  [ "$target" != windows ] || zi="$zi -include cmath -include $z/node/Metrics.hpp"
  export -f cxx; export opt defs zi CXX o
  for f in "$z"/node/*.cpp "$z"/osdep/OSUtils.cpp; do echo "$f"; done | xargs -P "$jobs" -I{} bash -c 'f={}; fl=; case $f in *aesni*) case $GOARCH in amd64) fl="-maes -mssse3 -msse4.1 -mpclmul";; esac;; *armcrypto*) [ "$GOARCH" = arm64 ] && fl="-march=armv8-a+crypto";; esac; "$CXX" -std=c++17 $opt $defs -w -DNDEBUG $fl $zi -c "$f" -o "$o/obj/zt/$(basename "$f" .cpp).o"'
  $AR rcs "$lib/libztcore.a" "$o"/obj/zt/*.o
fi
"$CXX" -std=c++17 $opt $defs -w -include cmath -I"$src/zerotier/node" -I"$src/zerotier/ext/prometheus-cpp-lite-1.0/core/include" -I"$src/zerotier/ext/prometheus-cpp-lite-1.0/simpleapi/include" -I"$src/zerotier/ext/prometheus-cpp-lite-1.0/3rdparty/http-client-lite/include" -iquote "$here/zt" -c zt/zt.cpp -o "$o/obj/ztc.o"
# Only this one: next to it there are others with the names of the system's.
mkdir -p "$o/tap"; cp "$src/tap-windows/src/tap-windows.h" "$o/tap"
inc=$o/openssl/include; asio=$src/asio/include; [ -d "$asio" ] || asio=$src/asio/asio/include
cxx -w -DASIO_STANDALONE -DUSE_ASIO -DUSE_OPENSSL -DHAVE_LZ4 -DOPENVPN_EXTERNAL_TUN_FACTORY -DNDEBUG -I"$src/openvpn3" -I"$asio" -I"$src/fmt/include" -I"$src/lz4/lib" -I"$inc" -I"$src/openssl/include" -I"$o/tap" -iquote "$here/ovpn" -c ovpn/ovpn.cpp -o "$o/obj/ovpnc.o"
cxx -w -DASIO_STANDALONE -DUSE_ASIO -DUSE_OPENSSL -DHAVE_LZ4 -DNDEBUG -I"$src/openvpn3" -I"$asio" -I"$src/fmt/include" -I"$src/lz4/lib" -I"$inc" -I"$src/openssl/include" -c "$src/openvpn3/openvpn/crypto/data_epoch.cpp" -o "$o/obj/epoch.o"
rm -f "$lib/libshim.a"; $AR rcs "$lib/libshim.a" "$o/obj/ztc.o" "$o/obj/ovpnc.o" "$o/obj/epoch.o"

mkdir -p "out/$target"
export CGO_ENABLED=1 CGO_LDFLAGS_ALLOW='.*' CGO_LDFLAGS="-L$lib -lshim -lztcore -lssl -lcrypto -lparts $ldflags $std"
if [ "$target" = linux ] && [ -z "${NO_TESTS:-}" ]; then go vet . && go test -v ./...; fi
x=(); [ "$target" != windows ] || x=(-H=windowsgui)
go build -trimpath -buildvcs=false -ldflags "-s -w -linkmode=external ${x[*]:-}" -o "out/$target/$exe" .
ls -l "out/$target"
