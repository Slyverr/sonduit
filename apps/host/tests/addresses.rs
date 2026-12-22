use sonduit::addresses::parse;

#[test]
fn loopback_and_virtual_interfaces_are_left_out_and_usb_comes_first() {
  let output = "\
1: lo    inet 127.0.0.1/8 scope host lo
2: wlp2s0    inet 192.168.1.10/24 brd 192.168.1.255 scope global wlp2s0
3: docker0    inet 172.17.0.1/16 brd 172.17.255.255 scope global docker0
4: br-4f1a    inet 172.18.0.1/16 scope global br-4f1a
5: enp0s20u1    inet 192.168.42.100/24 scope global enp0s20u1
";
  assert_eq!(parse(output), ["192.168.42.100", "192.168.1.10"]);
}
