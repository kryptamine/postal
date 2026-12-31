{
  description = "Postal: a keyboard-driven mail client for the terminal";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    # Only for this flake's checks; a user's Home Manager comes from their own
    # configuration.
    home-manager = {
      url = "github:nix-community/home-manager";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      home-manager,
    }:
    let
      lib = nixpkgs.lib;
      # nixpkgs 26.11 dropped x86_64-darwin, so Intel Macs keep the release
      # binary.
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
      ];
      forAllSystems = f: lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
    in
    {
      packages = forAllSystems (pkgs: rec {
        postal = pkgs.callPackage ./nix/package.nix { };
        default = postal;
      });

      overlays.default = final: _prev: {
        postal = final.callPackage ./nix/package.nix { };
      };

      homeModules = {
        postal =
          { pkgs, ... }:
          {
            imports = [ ./nix/home-manager.nix ];
            _module.args.postalPackage = self.packages.${pkgs.stdenv.hostPlatform.system}.postal;
          };
        default = self.homeModules.postal;
      };
      # The name home-manager's docs used before homeModules.
      homeManagerModules = self.homeModules;

      devShells = forAllSystems (pkgs: {
        default = pkgs.mkShell {
          inputsFrom = [ self.packages.${pkgs.stdenv.hostPlatform.system}.postal ];
          # The rest of `make check`.
          packages = with pkgs; [
            cargo-nextest
            cargo-deny
            shellcheck
            stylua
            neovim
            clang-tools
            clippy
            rustfmt
          ];
        };
      });

      checks = forAllSystems (
        pkgs:
        import ./nix/checks.nix {
          inherit pkgs home-manager;
          module = self.homeModules.postal;
          postal = self.packages.${pkgs.stdenv.hostPlatform.system}.postal;
        }
      );
    };
}
