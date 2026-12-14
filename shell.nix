{ pkgs ? import <nixpkgs> {} }:

pkgs.mkShell {
  packages = with pkgs; [
    rustup
    qemu
    gnumake
    curl
    libisoburn
    perl
    xz
  ];
}
