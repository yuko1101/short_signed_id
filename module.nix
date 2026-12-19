self: {
  config,
  lib,
  pkgs,
  ...
}: let
  cfg = config.services.short-signed-id;
in {
  options.services.short-signed-id = {
    instances = lib.mkOption {
      default = {};
      type = lib.types.attrsOf (lib.types.submodule ({name, ...}: {
        options = {
          bind = lib.mkOption {
            type = lib.types.str;
          };
          keyFile = lib.mkOption {
            type = lib.types.str;
          };
          apiKeyFile = lib.mkOption {
            type = lib.types.str;
            default = "";
          };
          domainFile = lib.mkOption {
            type = lib.types.str;
            default = "";
          };
          disableNew = lib.mkOption {
            type = lib.types.bool;
            default = false;
          };
          user = lib.mkOption {
            type = lib.types.str;
          };
          group = lib.mkOption {
            type = lib.types.str;
          };
        };
      }));
    };
  };

  config = {
    systemd.services = lib.mapAttrs' (name: instance:
      lib.nameValuePair "short-signed-id-${name}" {
        wantedBy = ["multi-user.target"];
        serviceConfig = {
          ExecStart = let
            args =
              [
                "--bind"
                (lib.escapeShellArg instance.bind)
                "--key-file"
                (lib.escapeShellArg instance.keyFile)
              ]
              ++ lib.optionals (instance.apiKeyFile != "") ["--api-key" "`cat ${lib.escapeShellArg instance.apiKeyFile}`"]
              ++ lib.optionals (instance.domainFile != "") ["--domain" "`cat ${lib.escapeShellArg instance.domainFile}`"]
              ++ lib.optional instance.disableNew "--disable-new";
            script = pkgs.writeShellScript "${name}-server-app" ''
              ${self.packages.${pkgs.stdenv.hostPlatform.system}.default}/bin/server_app ${lib.concatStringsSep " " args}
            '';
          in "${script}";
          Restart = "always";
          RestartSec = 3;
          User = instance.user;
          Group = instance.group;
        };
      })
    cfg.instances;

    users = let
      concatMapAttrsRecursive = f: set:
        lib.foldl'
        (acc: name: lib.recursiveUpdate acc (f name set.${name}))
        {}
        (lib.attrNames set);
    in
      concatMapAttrsRecursive (name: instance: {
        groups.${instance.group} = {};
        users.${instance.user} = {
          group = instance.group;
          isSystemUser = true;
        };
      })
      cfg.instances;
  };
}
