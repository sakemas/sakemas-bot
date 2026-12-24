{ config, lib, pkgs, ... }:

with lib;

let
  cfg = config.services.sakemas-bot;
in
{
  options.services.sakemas-bot = {
    enable = mkEnableOption "SAKEM@S Discord bot";

    package = mkOption {
      type = types.package;
      default = pkgs.sakemas-bot or (throw "No sakemas-bot package available");
      description = "The SAKEM@S bot package to run.";
    };

    secretsFile = mkOption {
      type = types.path;
      default = "/etc/sakemas-bot/secrets.env";
      description = ''
        systemd EnvironmentFile path containing secrets such as DISCORD_TOKEN
        and BOT_IDENTITY_PEM.

        The file must be in KEY=VALUE format (systemd EnvironmentFile format).
        Example:

          DISCORD_TOKEN=...
          DATA_CANISTER_ID=...
          BOT_IDENTITY_PEM=...
          VC_ANNOUNCEMENT_CHANNEL=...
          WELCOME_CHANNEL=...
          CAUTION_CHANNEL=...
          INTRODUCTION_CHANNEL=...
          X_POSTER_CHANNEL=...
          TWITTER_CLIENT_ID=...
          TWITTER_CLIENT_SECRET=...

        Do not commit this file to the repository.
      '';
    };
  };

  config = mkIf cfg.enable {
    users.users.sakemas-bot = {
      isSystemUser = true;
      group = "sakemas-bot";
      home = "/var/lib/sakemas-bot";
      createHome = true;
      description = "SAKEM@S bot daemon user";
    };

    users.groups.sakemas-bot = { };

    systemd.services.sakemas-bot = {
      description = "SAKEM@S Discord bot";
      wantedBy = [ "multi-user.target" ];
      after = [ "network-online.target" ];
      wants = [ "network-online.target" ];

      serviceConfig = {
        Type = "simple";
        User = "sakemas-bot";
        Group = "sakemas-bot";
        WorkingDirectory = "/var/lib/sakemas-bot";
        EnvironmentFile = cfg.secretsFile;
        ExecStart = "${cfg.package}/bin/sakemas-bot";
        Restart = "on-failure";
        RestartSec = "10s";
        UMask = "0027";

        # Hardening
        NoNewPrivileges = true;
        PrivateTmp = true;
        ProtectSystem = "strict";
        ProtectHome = true;
        ReadWritePaths = "/var/lib/sakemas-bot";
      };
    };

    systemd.tmpfiles.rules = [
      "d /etc/sakemas-bot 0750 root root -"
      "d /var/lib/sakemas-bot 0750 sakemas-bot sakemas-bot -"
    ];
  };
}
