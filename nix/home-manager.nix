# programs.postal: the package on PATH, config.toml from settings, the
# secret files, the mailto: desktop entry. The decisions are in
# docs/adr/0048-postal-ships-as-a-flake-with-a-home-manager-module.md
{
  config,
  lib,
  pkgs,
  postalPackage,
  ...
}:

let
  inherit (lib) mkOption types;

  cfg = config.programs.postal;
  toml = pkgs.formats.toml { };
  dir = "${config.xdg.configHome}/postal";

  configFile = pkgs.runCommand "postal-config.toml" { } ''
    {
      echo '# Written by programs.postal in Home Manager. Postal may change it;'
      echo '# the next home-manager switch puts this back.'
      cat ${toml.generate "postal-settings.toml" cfg.settings}
    } > "$out"
  '';

  writesConfig = cfg.settings != { };
  store = (cfg.settings.secrets or { }).store or "keychain";

  configPath = "${dir}/config.toml";
  # Beside config.toml, not in it: postal drops a key set back to its default
  # with the comments above it. Home Manager removes the link once settings
  # are empty, so a file written by hand after that is not taken for ours.
  markerPath = "${dir}/.home-manager";
in
{
  options.programs.postal = {
    enable = lib.mkEnableOption "postal, the terminal mail client";

    package = mkOption {
      type = types.package;
      default = postalPackage;
      defaultText = lib.literalExpression "postal.packages.\${system}.postal";
      description = "The postal package to put on PATH.";
    };

    settings = mkOption {
      inherit (toml) type;
      default = { };
      description = ''
        config.toml, with the keys postal reads. Put every account in
        `account`: postal takes the top-level `imap` and `smtp` as defaults
        for all of them. Empty, with no secretFiles, leaves config.toml
        alone; otherwise each switch replaces it, undoing what postal wrote
        there.
      '';
      example = lib.literalExpression ''
        {
          notify = "always";
          account = [
            { email = "jane@example.com"; provider = "google"; }
            {
              email = "jane@example.org";
              provider = "other";
              imap = { host = "imap.example.org"; port = 993; tls = true; };
              smtp = { host = "smtp.example.org"; port = 465; tls = true; };
            }
          ];
        }
      '';
    };

    secretFiles = mkOption {
      type = types.attrsOf types.str;
      default = { };
      description = ''
        Per address, a file holding the account's secret (app password or
        OAuth refresh token), such as a sops-nix or agenix secret. Give a
        path string: a path literal is copied into the world-readable store.
        Each switch copies it to postal/secrets/<address> at 0600, and sets
        secrets.store = "file".
      '';
      example = lib.literalExpression ''
        { "jane@example.com" = config.sops.secrets.postal-jane.path; }
      '';
    };

    mailto.enable = mkOption {
      type = types.bool;
      default = true;
      description = ''
        On Linux, make postal the handler of mailto: links, as
        `postal setup-mailto` does. The default handler is only written
        with xdg.mimeApps.enable.
      '';
    };
  };

  config = lib.mkIf cfg.enable (
    lib.mkMerge [
      {
        assertions = [
          {
            assertion = cfg.secretFiles == { } || store == "file";
            message = ''programs.postal.secretFiles needs settings.secrets.store = "file": the keychain cannot read a declared file.'';
          }
        ];

        home.packages = [ cfg.package ];

        # Conditional as a whole: an empty secrets table would count as
        # settings and make the module write config.toml.
        programs.postal.settings = lib.mkIf (cfg.secretFiles != { }) {
          secrets.store = lib.mkDefault "file";
        };
      }

      (lib.mkIf writesConfig {
        home.file.${markerPath}.text = "config.toml is written by programs.postal in Home Manager.\n";

        # Copied, not linked: postal writes through a link, and a store link is
        # read-only. Without the marker the file is backed up as home-manager
        # backs up a file in a link's way; postalBackup reads postalForeign.
        home.activation.postalCheck = lib.hm.dag.entryBefore [ "writeBoundary" ] ''
          postalForeign=
          if [[ -e "${configPath}" ]] && [[ ! -e "${markerPath}" ]]; then
            postalForeign=1
          fi
          if [[ -n $postalForeign && -z ''${HOME_MANAGER_BACKUP_COMMAND:-} ]]; then
            if [[ -z ''${HOME_MANAGER_BACKUP_EXT:-} ]]; then
              errorEcho "Existing file '${configPath}' would be clobbered; move it aside with 'home-manager switch -b backup', or home-manager.backupFileExtension in the NixOS or nix-darwin module."
              exit 1
            elif [[ -e "${configPath}.$HOME_MANAGER_BACKUP_EXT" && -z ''${HOME_MANAGER_BACKUP_OVERWRITE:-} ]]; then
              errorEcho "Existing file '${configPath}.$HOME_MANAGER_BACKUP_EXT' would be clobbered by backing up '${configPath}'."
              exit 1
            fi
          fi
        '';

        # linkGeneration links the marker, so the backup goes before it and the
        # writes after: a switch that stops anywhere can be run again.
        home.activation.postalBackup = lib.hm.dag.entryBetween [ "linkGeneration" ] [ "writeBoundary" ] ''
          if [[ -n $postalForeign ]]; then
            if [[ -n ''${HOME_MANAGER_BACKUP_COMMAND:-} ]]; then
              run $HOME_MANAGER_BACKUP_COMMAND "${configPath}"
            else
              run mv -f "${configPath}" "${configPath}.$HOME_MANAGER_BACKUP_EXT"
            fi
          fi
        '';

        home.activation.postal = lib.hm.dag.entryAfter [ "linkGeneration" ] (
          ''
            run install -Dm644 ${configFile} "${configPath}"
          ''
          + lib.optionalString (cfg.secretFiles != { }) ''
            run install -d -m700 "${dir}/secrets"
          ''
          + lib.concatStrings (
            lib.mapAttrsToList (email: source: ''
              source=${lib.escapeShellArg source}
              secret="${dir}/secrets/"${lib.escapeShellArg (lib.toLower email)}
              # sops-nix may decrypt after activation: keep the last copy.
              if [[ -e $source ]]; then
                run install -m600 "$source" "$secret"
              else
                warnEcho "programs.postal: '$source' is not there yet; '$secret' stays as it was."
              fi
            '') cfg.secretFiles
          )
        );
      })

      (lib.mkIf (cfg.mailto.enable && pkgs.stdenv.hostPlatform.isLinux) {
        xdg.dataFile."applications/postal.desktop".text = ''
          [Desktop Entry]
          Type=Application
          Name=Postal
          Comment=Write the mail a mailto: link holds
          Exec="${lib.getExe cfg.package}" %u
          Terminal=true
          NoDisplay=true
          MimeType=x-scheme-handler/mailto;
        '';

        xdg.mimeApps.defaultApplications."x-scheme-handler/mailto" = [ "postal.desktop" ];
      })
    ]
  );
}
