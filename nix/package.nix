{
  lib,
  rustPlatform,
  aws-lc,
  sqlite,
  pkg-config,
}:

rustPlatform.buildRustPackage {
  pname = "postal";
  version = (lib.importTOML ../Cargo.toml).package.version;

  src = lib.fileset.toSource {
    root = ../.;
    fileset = lib.fileset.unions [
      ../Cargo.toml
      ../Cargo.lock
      ../build.rs
      ../src
      ../cpp
      ../vendor
      ../LICENSE
    ];
  };

  cargoLock.lockFile = ../Cargo.lock;

  # nixpkgs' cargo setup hook points the -sys crates at system libraries
  # through pkg-config, so aws-lc and sqlite are not built from source.
  nativeBuildInputs = [ pkg-config ];
  buildInputs = [
    aws-lc
    sqlite
  ];

  # CI owns the test suite: it needs cargo-nextest and Neovim.
  doCheck = false;

  meta = {
    description = "A keyboard-driven mail client for the terminal: Gmail, iCloud and any IMAP server";
    homepage = "https://postalmail.dev";
    license = lib.licenses.mit;
    mainProgram = "postal";
    platforms = lib.platforms.linux ++ lib.platforms.darwin;
  };
}
