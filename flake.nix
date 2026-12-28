{
  # https://log.woodweb.ca/articles/rust-flake/
  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";
    flake-parts.url = "github:hercules-ci/flake-parts";
    rust-overlay.url = "github:oxalica/rust-overlay";
  };

  outputs =
    inputs:
    inputs.flake-parts.lib.mkFlake { inherit inputs; } {
      systems = [ "x86_64-linux" ];
      perSystem =
        {
          config,
          self',
          pkgs,
          lib,
          system,
          ...
        }:
        let
          runtimeDeps = with pkgs; [
            tree-sitter
            nodejs
            python3
          ];
          buildDeps = with pkgs; [ ];
          devDeps = with pkgs; [
            wasm-pack
            wasm-bindgen-cli
            binaryen
          ];

          interpreter = pkgs.rustPlatform.buildRustPackage {
            pname = "basic2-interpreter";
            inherit (cargoToml.package) version;
            src = ./.;
            cargoLock.lockFile = ./Cargo.lock;
            cargoBuildFlags = [ "-p" "interpreter" ];
            cargoTestFlags = [ "-p" "interpreter" ];
            buildFeatures = [ "interpreter" ];
            checkFeatures = [ "interpreter" ];
            nativeBuildInputs = [ pkgs.makeWrapper ];
            B2_PRELUDE = "${./prelude}";
            postInstall = ''
              mkdir -p $out/share/basic2
              cp -r prelude $out/share/basic2/prelude
              wrapProgram $out/bin/interpreter \
                --set-default B2_PRELUDE $out/share/basic2/prelude
            '';
          };

          cargoToml = fromTOML (builtins.readFile ./Cargo.toml);
          msrv = cargoToml.package.rust-version;

          rustPackage =
            features:
            (pkgs.makeRustPlatform {
              cargo = pkgs.rust-bin.stable.latest.minimal;
              rustc = pkgs.rust-bin.stable.latest.minimal;
            }).buildRustPackage
              {
                inherit (cargoToml.package) name version;
                src = ./.;
                cargoLock.lockFile = ./Cargo.lock;
                buildFeatures = features;
                buildInputs = runtimeDeps;
                nativeBuildInputs = buildDeps;
                # Uncomment if your cargo tests require networking or otherwise
                # don't play nicely with the Nix build sandbox:
                # doCheck = false;
              };
          tsConfigDir = pkgs.writeTextDir "config.json" (
              builtins.toJSON { parser-directories = [ "/var/empty" ]; }
            );

          mkDevShell =
            rustc:
            pkgs.mkShell {
              TREE_SITTER_DIR = tsConfigDir;
              LD_LIBRARY_PATH = lib.makeLibraryPath [ pkgs.ncurses ];
              shellHook = ''
                export RUST_SRC_PATH=${pkgs.rustPlatform.rustLibSrc}
              '';
              buildInputs = runtimeDeps;
              nativeBuildInputs = buildDeps ++ devDeps ++ [
                (rustc.override { targets = [ "wasm32-unknown-unknown" ]; })
              ];
            };
        in
        {
          _module.args.pkgs = import inputs.nixpkgs {
            inherit system;
            overlays = [ (import inputs.rust-overlay) ];
          };

          packages.default = self'.packages.basic2;
          devShells.default = self'.devShells.stable;

          packages.tree-sitter-basic2 = pkgs.tree-sitter.buildGrammar {
            language = "basic2";
            version = "0.1.0";
            src = ./tree-sitter;
          };

          packages.basic2-interpreter = interpreter;

          packages.basic2 = (rustPackage "");

          devShells.nightly = (
            mkDevShell (pkgs.rust-bin.selectLatestNightlyWith (toolchain: toolchain.default))
          );
          devShells.stable = (mkDevShell pkgs.rust-bin.stable.latest.default);
          devShells.msrv = (mkDevShell pkgs.rust-bin.stable.${msrv}.default);
        };
    };
}
