{
  pkgs,
  home-manager,
  module,
  postal,
}:

let
  inherit (pkgs) lib;

  home = "/home/postal-check";

  homeWith =
    programsPostal:
    (home-manager.lib.homeManagerConfiguration {
      inherit pkgs;
      modules = [
        module
        {
          home.username = "postal-check";
          home.homeDirectory = home;
          home.stateVersion = "25.11";
          programs.postal = {
            enable = true;
          }
          // programsPostal;
        }
      ];
    }).config;

  declared = homeWith {
    settings = {
      notify = "always";
      account = [
        {
          email = "me@example.com";
          provider = "other";
          imap.host = "imap.custom.invalid";
          smtp.host = "smtp.custom.invalid";
        }
        # No servers of its own: postal must not lend it the first account's.
        {
          email = "Work@Example.invalid";
          provider = "other";
        }
      ];
    };
    secretFiles = {
      "me@example.com" = "${home}/me";
      "Work@Example.invalid" = "${home}/work";
    };
  };

  # The module's entries in the order home-manager runs them, linkGeneration
  # cut down to the marker: the whole script needs a Nix profile the sandbox
  # lacks. The check points the home at a scratch directory when it runs.
  steps = lib.concatMapStrings (
    entry:
    if entry.name == "linkGeneration" then
      ''
        ln -sfn ${declared.home-files}/.config/postal/.home-manager "${home}/.config/postal/"
      ''
    else
      lib.optionalString (lib.hasPrefix "postal" entry.name) entry.data
  ) (home-manager.lib.hm.dag.topoSort declared.home.activation).result;

  activation = pkgs.writeText "postal-activation" ''
    run() { "$@"; }
    errorEcho() { echo "$*" >&2; }
    warnEcho() { echo "$*" >&2; }
    ${steps}
  '';

  expect = condition: message: if condition then true else throw "nix/checks.nix: ${message}";
  # home-manager throws on a failed assertion as soon as config is read.
  evaluates =
    store:
    (builtins.tryEval (
      builtins.seq (homeWith {
        settings.secrets.store = store;
        secretFiles."me@example.com" = "${home}/me";
      }) true
    )).success;

  modulesAgree =
    expect (!(homeWith { }).home.activation ? postal) "empty settings must leave config.toml alone"
    && expect (
      !(homeWith { }).home.file ? "${home}/.config/postal/.home-manager"
    ) "empty settings must not claim config.toml"
    && expect (evaluates "file") "secretFiles with the file store must evaluate"
    && expect (!evaluates "keychain") "secretFiles with the keychain store must fail an assertion";
in
{
  inherit postal;

  home-manager-module =
    assert modulesAgree;
    pkgs.runCommand "postal-home-manager-module-check" { } ''
      export HOME="$TMPDIR/home"
      export XDG_CONFIG_HOME="$HOME/.config" XDG_CACHE_HOME="$HOME/.cache"
      export XDG_STATE_HOME="$HOME/.local/state" XDG_DATA_HOME="$HOME/.local/share"
      config="$XDG_CONFIG_HOME/postal/config.toml"
      secrets="$XDG_CONFIG_HOME/postal/secrets"
      mkdir -p "$XDG_CONFIG_HOME/postal"
      sed "s|${home}|$HOME|g" ${activation} > activate.sh
      activate() { bash -e activate.sh; }
      echo me-token > "$HOME/me"
      echo work-token > "$HOME/work"

      # A config.toml the module did not write stops the switch untouched,
      # and moves aside under home-manager's -b.
      echo 'notify = "never"' > "$config"
      cp "$config" handwritten
      if activate 2> refused.err; then
        echo "a handwritten config.toml was overwritten" >&2; exit 1
      fi
      grep -q 'would be clobbered' refused.err
      cmp handwritten "$config"

      # A backup that fails leaves the file foreign, so it is still refused.
      if HOME_MANAGER_BACKUP_COMMAND=false activate; then
        echo "a failed backup did not stop the switch" >&2; exit 1
      fi
      if activate 2> refused.err; then
        echo "a failed backup made config.toml the module's" >&2; exit 1
      fi
      cmp handwritten "$config"

      # A switch that stops on a secret has backed the file up already: the
      # next one passes without -b.
      chmod 000 "$HOME/me"
      if HOME_MANAGER_BACKUP_EXT=backup activate; then
        echo "an unreadable secret did not stop the switch" >&2; exit 1
      fi
      chmod 600 "$HOME/me"
      activate
      cmp handwritten "$config.backup"
      test ! -L "$config"
      test "$(stat -c %a "$config")" = 644
      test "$(stat -c %a "$secrets")" = 700
      test "$(stat -c %a "$secrets/me@example.com")" = 600
      cmp "$HOME/me" "$secrets/me@example.com"
      cmp "$HOME/work" "$secrets/work@example.invalid"

      # Each account reaches its own servers; DNS fails, naming the host.
      ${lib.getExe postal} folder sync > sync.out 2>&1 || true
      grep -q '^me@example.com: cannot connect to imap.custom.invalid:993' sync.out
      grep -q '^work@example.invalid: cannot connect to imap.example.invalid:993' sync.out

      # Postal parses the file and names a key it does not know.
      echo 'colour = true' >> "$config"
      if ${lib.getExe postal} folder sync > bad.out 2>&1; then
        echo "postal took an unknown key" >&2; exit 1
      fi
      grep -q 'colour' bad.out

      # What postal changed goes back on the next switch, with no backup
      # asked for; a secret not decrypted yet keeps its last copy.
      rm "$HOME/me"
      activate 2> again.err
      if grep -q colour "$config"; then
        echo "the switch kept a runtime edit" >&2; exit 1
      fi
      grep -q 'is not there yet' again.err
      echo me-token | cmp - "$secrets/me@example.com"

      # Postal drops a key set back to its default, and the comments above it
      # go too: the file is still the module's.
      sed -i '1,/^notify/d' "$config"
      activate
      grep -q '^notify = "always"$' "$config"

      # A dangling link holds nothing to back up, so it is simply replaced.
      rm "$config"
      ln -s /nonexistent/config.toml "$config"
      activate
      test ! -L "$config"
      grep -q '^notify = "always"$' "$config"

      touch "$out"
    '';
}
