use ovmf_prebuilt::{Arch, FileType, Prebuilt, Source};
use std::env;
use std::path::PathBuf;
use std::process::{Command, exit};

fn main() {
    let kernel_path = PathBuf::from(
        env::args()
            .nth(1)
            .expect("expected path to kernel test binary"),
    );

    let file_stem = kernel_path
        .file_stem()
        .expect("expected kernel test binary to have a file stem")
        .to_str()
        .expect("expected kernel test binary file stem to be valid UTF-8");

    let uefi = match env::args().nth(2).map(|s| s.to_lowercase()) {
        Some(ref s) if s == "uefi" => true,
        Some(ref s) if s == "bios" => false,
        Some(ref s) if s == "-h" || s == "--help" => {
            println!("Usage: {} [uefi|bios]", env::args().nth(0).unwrap());
            println!("  uefi  - boot using OVMF (UEFI)");
            println!("  bios  - boot using legacy BIOS");
            exit(0);
        }
        _ => {
            eprintln!("Usage: {} [uefi|bios]", env::args().nth(0).unwrap());
            exit(1);
        }
    };

    let out_dir = kernel_path.parent().unwrap();

    let mut cmd = Command::new("qemu-system-x86_64");
    // print serial output to the shell
    cmd.arg("-serial").arg("mon:stdio");
    // don't display video output
    //   cmd.arg("-display").arg("none");
    // enable the guest to exit qemu
    cmd.arg("-device")
        .arg("isa-debug-exit,iobase=0xf4,iosize=0x04");
    cmd.arg("-cpu").arg("max");

    if uefi {
        let uefi_path = out_dir.join(format!("{}-uefi.img", file_stem));

        bootloader::UefiBoot::new(&kernel_path)
            .create_disk_image(&uefi_path)
            .unwrap();

        let prebuilt =
            Prebuilt::fetch(Source::LATEST, "target/ovmf").expect("failed to update prebuilt");

        let code = prebuilt.get_file(Arch::X64, FileType::Code);
        let vars = prebuilt.get_file(Arch::X64, FileType::Vars);

        cmd.arg("-drive")
            .arg(format!("format=raw,file={}", uefi_path.display()));
        cmd.arg("-drive").arg(format!(
            "if=pflash,format=raw,unit=0,file={},readonly=on",
            code.display()
        ));
        // copy vars and enable rw instead of snapshot if you want to store data (e.g. enroll secure boot keys)
        cmd.arg("-drive").arg(format!(
            "if=pflash,format=raw,unit=1,file={},snapshot=on",
            vars.display()
        ));
    } else {
        #[cfg(feature = "bios")]
        {
            let bios_path = out_dir.join(format!("{}-bios.img", file_stem));
            bootloader::BiosBoot::new(&kernel_path)
                .create_disk_image(&bios_path)
                .unwrap();
            println!("--- running BIOS test image ---");
            cmd.arg("-drive")
                .arg(format!("format=raw,file={}", bios_path.display()));
        }
        #[cfg(not(feature = "bios"))]
        {
            eprintln!("BIOS boot is not supported in this build");
            exit(1);
        }
    }

    let mut child = cmd.spawn().expect("failed to start qemu-system-x86_64");
    let status = child.wait().expect("failed to wait on qemu");
    exit(match status.code() {
        None => {
            eprintln!("qemu terminated by signal");
            3
        }
        Some(33) => 0, // known: (0x10 << 1) | 1
        Some(35) => 1, // known: (0x11 << 1) | 1
        Some(other) => {
            eprintln!("qemu exited with code {other} (unknown)");
            2
        }
    });
}
