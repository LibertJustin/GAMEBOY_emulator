use gb_core::Cartridge;

fn make_test_rom(cart_type: u8, num_banks: usize, ram_code: u8) -> Vec<u8> {
    let mut rom = vec![0u8; num_banks * 0x4000];
    rom[0x0147] = cart_type;
    rom[0x0149] = ram_code;
    for (bank, chunk) in rom.chunks_exact_mut(0x4000).enumerate() {
        chunk[0] = (bank & 0xFF) as u8;
        chunk[1] = ((bank >> 8) & 0xFF) as u8;
    }
    rom
}

#[test]
fn mbc1_banking_and_mode_switching() {
    let rom = make_test_rom(0x03, 64, 0x03);
    let mut cart = Cartridge::from_bytes(rom).unwrap();

    // Bank 0 defaults to 1 in 0x4000..0x7FFF
    assert_eq!(cart.read_rom(0x0000), 0);
    assert_eq!(cart.read_rom(0x4000), 1);

    // Writing 0 to 0x2000 still selects bank 1
    cart.write_rom(0x2000, 0x00);
    assert_eq!(cart.read_rom(0x4000), 1);

    // Select bank 5
    cart.write_rom(0x2000, 0x05);
    assert_eq!(cart.read_rom(0x4000), 5);

    // Mode 1 shifts bank 0 window using upper 2 bits
    cart.write_rom(0x4000, 0x01); // high = 1 -> bank 32
    cart.write_rom(0x6000, 0x01); // mode 1
    assert_eq!(cart.read_rom(0x0000), 32);
    assert_eq!(cart.read_rom(0x4000), 37);

    // RAM enable & battery save round-trip
    cart.write_rom(0x0000, 0x0A);
    cart.write_ram(0xA000, 0x42);
    assert_eq!(cart.read_ram(0xA000), 0x42);

    let saved = cart.save_ram().unwrap().to_vec();
    let mut cart2 = Cartridge::from_bytes(make_test_rom(0x03, 64, 0x03)).unwrap();
    cart2.load_save_ram(&saved);
    cart2.write_rom(0x0000, 0x0A);
    cart2.write_rom(0x4000, 0x01);
    cart2.write_rom(0x6000, 0x01);
    assert_eq!(cart2.read_ram(0xA000), 0x42);
}

#[test]
fn mbc2_bit8_control_and_nibble_ram() {
    let mut cart = Cartridge::from_bytes(make_test_rom(0x06, 16, 0x00)).unwrap();

    // Bit 8 = 1 selects ROM bank
    cart.write_rom(0x2100, 0x03);
    assert_eq!(cart.read_rom(0x4000), 3);

    // Bit 8 = 0 enables RAM (does not change ROM bank)
    cart.write_rom(0x0000, 0x0A);
    cart.write_ram(0xA005, 0xAB);
    // Upper 4 bits read as 1, mirrored every 512 bytes
    assert_eq!(cart.read_ram(0xA005), 0xFB);
    assert_eq!(cart.read_ram(0xA205), 0xFB);
}

#[test]
fn mbc3_rtc_latch_and_rollover() {
    let mut cart = Cartridge::from_bytes(make_test_rom(0x10, 8, 0x03)).unwrap();
    cart.write_rom(0x0000, 0x0A); // enable RAM/RTC

    // Set seconds to 59, minutes to 59, hours to 23
    cart.write_rom(0x4000, 0x08);
    cart.write_ram(0xA000, 59);
    cart.write_rom(0x4000, 0x09);
    cart.write_ram(0xA000, 59);
    cart.write_rom(0x4000, 0x0A);
    cart.write_ram(0xA000, 23);

    // Advance 1 second (4,194,304 T-cycles)
    for _ in 0..1024 {
        cart.tick(4096);
    }

    // Latch RTC with 0x00 -> 0x01
    cart.write_rom(0x6000, 0x00);
    cart.write_rom(0x6000, 0x01);

    cart.write_rom(0x4000, 0x08);
    assert_eq!(cart.read_ram(0xA000), 0);
    cart.write_rom(0x4000, 0x09);
    assert_eq!(cart.read_ram(0xA000), 0);
    cart.write_rom(0x4000, 0x0A);
    assert_eq!(cart.read_ram(0xA000), 0);
    cart.write_rom(0x4000, 0x0B);
    assert_eq!(cart.read_ram(0xA000), 1);
}

#[test]
fn mbc5_bank_zero_and_9bit_addressing() {
    let mut cart = Cartridge::from_bytes(make_test_rom(0x1B, 300, 0x04)).unwrap();

    // Bank 0 stays bank 0 on MBC5
    cart.write_rom(0x2000, 0x00);
    cart.write_rom(0x3000, 0x00);
    assert_eq!(cart.read_rom(0x4000), 0);
    assert_eq!(cart.read_rom(0x4001), 0);

    // Select bank 260 (0x104)
    cart.write_rom(0x2000, 0x04);
    cart.write_rom(0x3000, 0x01);
    assert_eq!(cart.read_rom(0x4000), 0x04);
    assert_eq!(cart.read_rom(0x4001), 0x01);
}
