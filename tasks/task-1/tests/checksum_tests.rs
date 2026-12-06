use server::reliability::checksum::calculate_crc8;

#[test]
fn matches_known_check_value() {
    assert_eq!(calculate_crc8(b"123456789"), 0xF4);
}

#[test]
fn empty_data_gives_zero() {
    assert_eq!(calculate_crc8(b""), 0x00);
}

#[test]
fn same_data_gives_same_crc() {
    assert_eq!(calculate_crc8(b"hello"), calculate_crc8(b"hello"));
}

#[test]
fn different_data_gives_different_crc() {
    assert_ne!(calculate_crc8(b"hello"), calculate_crc8(b"hellp"));
}

#[test]
fn every_single_bit_error_changes_the_crc() {
    let data = b"hello world".to_vec();
    let original = calculate_crc8(&data);

    for byte in 0..data.len() {
        for bit in 0..8 {
            let mut broken = data.clone();
            broken[byte] ^= 1 << bit;

            assert_ne!(
                calculate_crc8(&broken),
                original,
                "bit error at byte {byte}, bit {bit} was not detected"
            );
        }
    }
}

#[test]
fn crc_over_data_plus_its_own_crc_is_zero() {
    let mut packet = b"hello world".to_vec();
    packet.push(calculate_crc8(&packet));

    assert_eq!(calculate_crc8(&packet), 0);
}