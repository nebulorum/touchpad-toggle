{
  description = "Single command to turn the touchpad on TongFang laptops with a Uniwill HID controller on/off";

  inputs = {
    nixpkgs.url = "https://channels.nixos.org/nixos-26.05/nixexprs.tar.zst";
  };

  outputs =
    { self, nixpkgs }:
    let
      # hidraw ioctls are Linux-only
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];

      packagesFor =
        pkgs:
        let
          crate = (builtins.fromTOML (builtins.readFile ./touchpad-toggle/Cargo.toml)).package;
        in
        rec {
          touchpad-toggle = pkgs.rustPlatform.buildRustPackage {
            inherit (crate) version description;
            pname = crate.name;

            src = pkgs.lib.cleanSourceWith {
              src = ./.;
              filter =
                path: type:
                pkgs.lib.cleanSourceFilter path type
                # jj metadata is not part of the build
                && !(pkgs.lib.hasInfix "/.jj" path);
            };

            cargoHash = "sha256-YkkkR56178FkLdt+KaSAEUW7MISMFViF2fWaXe850SM=";

            nativeBuildInputs = [ pkgs.pkg-config ];
            buildInputs = [ pkgs.systemd ];

            # postInstall = ''
            #   install -Dm644 rules/99-touchpad-toggle.rules $out/lib/udev/rules.d/99-touchpad-toggle.rules
            # '';

            meta = {
              mainProgram = "touchpad-toggle";
              license = pkgs.lib.licenses.mit;
              platforms = pkgs.lib.platforms.linux;
            };
          };

          default = touchpad-toggle;
        };
    in
    {
      packages = nixpkgs.lib.genAttrs systems (system: packagesFor nixpkgs.legacyPackages.${system});

      devShells = nixpkgs.lib.genAttrs systems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          inherit (packagesFor pkgs) touchpad-toggle;
        in
        {
          default = pkgs.mkShell {
            packages = [
              pkgs.clippy
              pkgs.rustfmt
            ];
            inputsFrom = [ touchpad-toggle ];
          };
        }
      );
    };
}
