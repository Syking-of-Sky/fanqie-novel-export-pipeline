//! 番茄 App 新版请求签名：x-gorgon / x-helios / x-medusa，x-argus 与 x-ladon 退化为时间戳。
//! 2026-12 起正文接口只认这套签名，旧签名（crypto::sign_request）请求 reader/full/v 只拿到空包。
//! 逐字节移植自 Daniel4871695/- 的 fanqie_all.py（Apache-2.0），单测向量由该实现生成。

use std::collections::VecDeque;
use std::sync::OnceLock;

use crate::crypto::{base64_decode, base64_encode, md5, sm3};
const MEDUSA_SIGN_KEY_HEX: &str = "8ebdfa3806ecc5cee79423e6029ed82540bc2218bb7eaef71cb691f7aa8aa2f5";
const MEDUSA_AES_KEY_HEX: &str = "f1593376766ea98d34f31b057a9d5be4";
const MEDUSA_AES_IV_HEX: &str = "1fe109a4125283f418de9e051a969e12";
const MEDUSA_SBOX_B64: &str = "+n0Ia5xZs0sEXznQOEqRmQBnpiCf9U2Ccybu3xhmgzOAAxn72f6uqqmwUsYL83klTni0NqxdGieeiNu9PGPsSRXBMB/cuFbUbM3KCUPINaPvHvSW0vwOcnuUhNHqRVpiAj/TEoE0K91+5ijypUYTATsh9mE3KSoN7Yyvv51cuyR2D3XkU4nhmI2xmmVwT1RMWKtub4sjxAcRDLrPoKSO2AU9FLLadMPX577Wf95IFj6FkKFVt3dCIsmGUC4X+WQxLJvxbRxEaOPpqJOXyzJX6+Vxaq3AzMfF/WAdoi1Hp+JRaV56zgpBtpWP97mH4DoGEIq1+FvV8LyS/3wvwugbQOwb2r26mJEMsiuDQTRn+wrYdrVGBVlhI3WQhyrjUBVMrLF5667llUcEaPCGPVGLD8qO5LlO8hKCvA7V9+8oJc9bXelqVQLhM76T5/WtnT45JKji+hdX0HoNCDDWuKON/QeaxB5uImSX0h2wv0VmP2zd2yeApxHcpsVS+MC2yFwAc2B7oBkTqsk1SEvTpM2fmfMQREBUfin0Bh+iq6EvPPavhWI2IX9e3yAas7Tm/3KEj2UmlFp36kN4x0rMLBRrxuh0U/zUHM4xcAMYjJY4MonxOl/X+alpt2M3WMI7w3HLnpIBigtNiJu7T21v4P6lSd5WFgntnMEt7oF92XzRLkJbTcGmXepE/UVOG6E/0YnhfS+q26utWcuxzpooyeD2cDlK1/8w9d28VzsRjbLuALbmGlp8+d7EzS6Au7lMpZ+ECMZvQmzwJ+eLOpxR+2chdUExp8ogQyq3v9l68rX4jCwjg0+PYKAEEzcU4wHFY2ZcdIHfWL1okD3SszT0GZMyKdZJrg1L2AeerB4tC0C4crp2EHGo5FYdSP7lwkeR2ocmnR+Ia8CYviUJlzOjhRZef9xuVOn3qcjow3fQgivsAmKKkg4+sA8F8/GWeDiGNhg8JM8KtFPMYWWkx5TVFX5t73kiNRJqjlIGVXtGZFCV4gzt0xcDopuZ6xz8r9Rzafpf9ywev8jh8592gHFIqpStZPuJxmDDMrNN0uBE3V+oscdoIzTJbRJ/t+sVvqnReJOgDJKk10fjisJwqyZBmnmn2BSFj8BvVtCMEbkuPOKdzw7eA11GPs04Qw8zWtkaZWwiO/wwpojqN6K0jY5RnNZA7vn4hPSul+nKCkVnVwQvg1zVxcSCtqORmB9KrJaBbssbCQivGJVJfVTt+hYxOtq4ZvWl8f4QAQZ0zGPffCgl9s6yT4vlvIdpu4YhBwA25wtQWZsc6GJYGWHyvSdeuh3mmUI9DSq13Fsp8C1MU3tqc04/df9LoTUXVXI5INOw/e8C7Hd+5CvbkMEFnnrUUmskEw==";
const BRANCH2_ORDERS_HEX: &str = "0f0704000908030a060b050d0e010c020f05080c0009020103070e060b0a0d04060500070c000a04080f010b0d09020e060b02050403080101070a000d0c090e0d070e0f0b0208030c0509010004060a0d0902060f0b0a040807000c0503010e0c090f07060f030e020d0405010b0a000c050a090e0802040407030f01060b000b0f0408020a0700090d06010e03050c0b060a0508020c03070f0e090d0001040906080f050800040a0b030d01020c0e090d0c0604070a03030f00080105020e01000d0f090a0b0e0402080703060c0501080a0c0f0905060b000304020e070d04080f000c0f0e0d0a01060207090503040205080d0b0a0606000e0f070c09030a08040f000b01060d0c0709030e05020a070b050f00020e0108030d0c0609040d070f08050f06040b0a0e0c090002030d0c020704010b0e0e08060f09050003";
const BRANCH2_SV: [u32; 64] = [
    0xa7aefe20, 0x7149f1d6, 0x47e4ca07, 0xe9b58f67, 0x93b924de, 0xc614d0f5, 0x38afe0ef, 0xb2bbad73,
    0xe24444c3, 0x9d3aec9b, 0xdf7b37e4, 0xd8b16d40, 0xf8ac31b8, 0x76b9a90b, 0x31d833ee, 0x953fce64,
    0x353595a4, 0x4609c13b, 0x36925008, 0x8c6d0925, 0x5df5c177, 0x1cfbf52b, 0x8a4fa7f0, 0x114ca35e,
    0x8193f984, 0x7a7a8733, 0x316ab4d5, 0x3c20cfc9, 0xa6d84453, 0x3a18500c, 0x798ec47a, 0x97a76b28,
    0x66c4ff96, 0x51716443, 0x0dd2fc3b, 0xb5696da7, 0xbbeb3ac5, 0x5c53d204, 0xd32608ce, 0x7279b9ec,
    0xf4188ecf, 0xf7d793db, 0x332cc491, 0xab76ae15, 0x9bebe727, 0x18a01384, 0x5be9f8a7, 0x5f90a754,
    0x39b663c0, 0x36673c83, 0x7c92f514, 0x9d7d94d7, 0xe2e8d9aa, 0x5f7e9ea9, 0x7abd4551, 0x569e05da,
    0x40a25632, 0x3df5a9a5, 0xbab37d80, 0x454286dc, 0x3f5d4e78, 0x03d7b75d, 0xb1fe4af7, 0xa5ab26a3,
];
const BRANCH0_IV: [u32; 6] = [
    0xc4a78580, 0xb3c0fd39, 0xc58c5686, 0xc9aa3ba7, 0xf5a7adf2, 0x963c2ed1,
];
pub(crate) const BRANCH0_TT: [u32; 64] = [
    0xebb64faf, 0x07aadcc2, 0xcf3187bf, 0xe01138ff, 0x6d0bfcff, 0x5a30a3be, 0xb41ad638, 0x34180eb8,
    0xf233eb6f, 0xb1a584cc, 0xccc30dc7, 0x47d1db51, 0xd55653de, 0x70a84fa1, 0x57473c12, 0xf76f0288,
    0x2c077f0a, 0xda0dcad0, 0xfbb86f6c, 0xfdc4cf00, 0x688a020d, 0xe676c6a6, 0x8cd6338b, 0x1a3c8d0e,
    0xcce8b06b, 0x6ad0ed0b, 0xa0522717, 0xdc71ac83, 0x2285db71, 0xd5b4dda6, 0x736f8650, 0x6560306c,
    0x617ce2a6, 0xe423417e, 0x0a40e143, 0x544e4032, 0x88dffb2a, 0x716c1ae0, 0x4c467a88, 0x05b23bb3,
    0xe1d0b866, 0xbaa3dcb8, 0xae3374d3, 0xc3381a50, 0x1702f75b, 0xfe6da368, 0xf0b4cf48, 0x4e0ffbb8,
    0x72aad10d, 0x26c53a3d, 0xf2bce0f6, 0xb4557581, 0x4a257fdd, 0x8c3182a2, 0xab0b3b86, 0x3d5dfb14,
    0x4f103634, 0xd37b52d7, 0x444eff16, 0xeb0a33d1, 0x6ca86f6e, 0x00284ba7, 0x08387cfa, 0x5fb37586,
];
pub(crate) const BRANCH0_INIT: [u32; 8] = [
    0x7aba4fc8, 0x67166507, 0x6403fa00, 0x340f512f, 0x3aab4d10, 0xb31d643a, 0xab4fabed, 0x804b3850,
];
const BRANCH0_ROUNDS: [[u32; 11]; 6] = [
    [101, 5, 7, 6, 3, 2, 1, 0, 5, 4, 3],
    [96, 0, 6, 7, 5, 3, 2, 1, 5, 4, 4],
    [96, 7, 6, 2, 1, 4, 0, 5, 4, 3, 5],
    [99, 3, 6, 2, 4, 5, 1, 0, 0, 7, 6],
    [96, 0, 5, 6, 7, 3, 1, 2, 5, 4, 4],
    [100, 2, 0, 3, 5, 4, 6, 7, 2, 1, 5],
];
const AES_CON2: [[usize; 4]; 4] = [
    [1, 0, 2, 3],
    [2, 0, 3, 1],
    [0, 1, 3, 2],
    [1, 0, 2, 3],
];
const AES_ORDER: [[usize; 16]; 4] = [
    [0, 9, 14, 11, 4, 13, 2, 7, 8, 1, 6, 15, 12, 5, 10, 3],
    [0, 9, 14, 15, 4, 13, 2, 7, 8, 1, 6, 3, 12, 5, 10, 11],
    [0, 9, 14, 7, 4, 13, 2, 11, 8, 1, 6, 3, 12, 5, 10, 15],
    [0, 9, 14, 11, 4, 13, 2, 7, 8, 1, 6, 15, 12, 5, 10, 3],
];
const AES_INIT_WORD: [u32; 4] = [
    0xca025ddc, 0x823dc546, 0xc9420583, 0xc298225f,
];
const GORGON_SDK_VERSION: u32 = 67503104;
const APP_ID: &str = "1967";
const CHANNEL_ID: &str = "1588093228";
fn hex_bytes(s: &str) -> Vec<u8> {
    hex::decode(s).expect("内置常量")
}

fn medusa_sbox() -> &'static [u8] {
    static SBOX: OnceLock<Vec<u8>> = OnceLock::new();
    SBOX.get_or_init(|| base64_decode(MEDUSA_SBOX_B64).expect("内置常量"))
}

// ------------------------------------------------------------------ 随机数
/// 签名用到的随机量；测试时固定下来对齐参考实现
#[derive(Clone, Copy)]
pub struct Entropy {
    pub env_launch: i64,
    pub env_pid: i64,
    pub now_secs: i64,
    pub message_random: u32,
    pub random: u32,
    pub packed_random: u32,
    pub gorgon_random: u32,
    pub helios_random: u32,
}

impl Entropy {
    pub fn draw(now_ms: u64) -> Self {
        let b: [u8; 16] = rand::random();
        let u32_at = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
        let n = u64::from_le_bytes(b[0..8].try_into().unwrap());
        Entropy {
            env_launch: 100 + (n % 21) as i64,
            env_pid: 10001 + (u16::from_le_bytes([b[8], b[9]]) % 2000) as i64,
            now_secs: (now_ms / 1000) as i64,
            message_random: u32_at(0),
            random: u32_at(4),
            packed_random: u32_at(8),
            gorgon_random: u16::from_le_bytes([b[12], b[13]]) as u32,
            helios_random: u32_at(12),
        }
    }
}

// ------------------------------------------------------------------ 查询串编码
fn encode_component(s: &str) -> String {
    let mut out = String::new();
    for &c in s.as_bytes() {
        if c.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&c) {
            out.push(c as char);
        } else {
            out.push_str(&format!("%{c:02X}"));
        }
    }
    out
}

pub(crate) fn encode_query(pairs: &[(String, String)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| format!("{}={}", encode_component(k), encode_component(v)))
        .collect::<Vec<_>>()
        .join("&")
}

// ------------------------------------------------------------------ 公共小件
pub(crate) fn get_iv(iv: u32, data: &[u8]) -> u32 {
    let mut value = iv;
    for (i, &b) in data.iter().enumerate() {
        if i & 1 == 0 {
            value = (value >> 4) ^ value ^ (value << 6) ^ b as u32;
        } else {
            value = !((value >> 7) ^ value ^ (b as u32 | (value << 12)));
        }
    }
    value
}

fn sum_md5(data: &[u8]) -> u32 {
    let mut check: u32 = 0x20220420;
    for (i, &d) in data.iter().take(12).enumerate() {
        let temp;
        if i & 1 == 0 {
            temp = (check >> 3) ^ check;
            check = d as u32 ^ (check << 7);
        } else {
            temp = (check >> 5) ^ check;
            check = !(d as u32 | (check << 11));
        }
        check ^= temp;
    }
    (check | 4) ^ 0x0100_0000
}

fn branch_of(query_sm3: &[u8], body_md5: &[u8], ts: &[u8]) -> u32 {
    let iv = get_iv(get_iv(get_iv(0x2023_0928, query_sm3), body_md5), ts);
    let low = iv & 15;
    low - ((low * 171) >> 9) * 3
}

// ------------------------------------------------------------------ x-gorgon
fn rc4_gorgon(data: &[u8], key: &[u8]) -> Vec<u8> {
    let mut s: [u8; 256] = std::array::from_fn(|i| i as u8);
    let mut j = 0usize;
    // App 里的变体：只做 s[i]=s[j]，不是标准 RC4 的交换
    for i in 0..256 {
        j = (j + s[i] as usize + key[i % key.len()] as usize) & 255;
        s[i] = s[j];
    }
    let (mut i, mut j) = (0usize, 0usize);
    data.iter()
        .map(|&d| {
            i += 1;
            j = (j + s[i & 255] as usize) & 255;
            let y = s[j];
            s[i & 255] = y;
            d ^ s[(y as usize * 2) & 255]
        })
        .collect()
}

fn x_gorgon(query: &str, body: Option<&[u8]>, khronos: u32, r: u32) -> String {
    let query_md5 = md5(query.as_bytes());
    let body_md5 = body.map(md5).unwrap_or([0; 16]);
    let mut payload = Vec::with_capacity(20);
    payload.extend_from_slice(&query_md5[..4]);
    payload.extend_from_slice(&body_md5[..4]);
    payload.extend_from_slice(&[0; 4]);
    payload.extend_from_slice(&GORGON_SDK_VERSION.to_le_bytes());
    payload.extend_from_slice(&khronos.to_be_bytes());
    let key = [0x4A, 0x40, 0x16, (r >> 8) as u8, 0x47, 0x6C, 0x01, r as u8];
    let mut out = rc4_gorgon(&payload, &key);
    let n = out.len();
    for i in 0..n {
        let swapped = out[i].rotate_left(4);
        let next = if i + 1 < n { out[i + 1] } else { out[0] };
        out[i] = !((next ^ swapped).reverse_bits() ^ 20);
    }
    let mut result = vec![0x84, 0x04, r as u8, (r >> 8) as u8, 0x40, 0x01];
    result.extend(out);
    hex::encode(result)
}

// ------------------------------------------------------------------ x-helios
pub(crate) fn diffuse(words: [u64; 4]) -> Vec<u64> {
    let mut table = vec![words[0]];
    let (mut b0, mut b8) = (words[0], words[1]);
    let mut queue: VecDeque<u64> = VecDeque::from([words[2], words[3]]);
    for i in 0..34u64 {
        let mut x8 = b8.rotate_right(8).wrapping_add(b0) ^ i;
        queue.push_back(x8);
        x8 ^= b0.rotate_right(61);
        table.push(x8);
        b0 = x8;
        b8 = queue.pop_front().unwrap();
    }
    table
}

fn x_helios(khronos: u32, r: u32) -> String {
    helios_with(khronos, r, APP_ID, CHANNEL_ID)
}

/// x-helios：以 md5(r ‖ aid) 为密钥，对 "<khronos>-<license>-<aid>" 做 34 轮 ARX
pub(crate) fn helios_with(khronos: u32, r: u32, app_id: &str, license: &str) -> String {
    let mut seed = r.to_le_bytes().to_vec();
    seed.extend_from_slice(app_id.as_bytes());
    let ascii = hex::encode(md5(&seed));
    let ascii = ascii.as_bytes();
    let words: [u64; 4] =
        std::array::from_fn(|i| u64::from_le_bytes(ascii[i * 8..i * 8 + 8].try_into().unwrap()));
    let table = diffuse(words);

    let text = format!("{khronos}-{license}-{app_id}");
    let text = text.as_bytes();
    let fill = (16 - text.len() % 16) as u8;
    let mut padded = vec![fill; (text.len() + 16) / 16 * 16];
    padded[..text.len()].copy_from_slice(text);

    let mut out = r.to_le_bytes().to_vec();
    for block in padded.chunks(16) {
        let mut a = u64::from_le_bytes(block[..8].try_into().unwrap());
        let mut b = u64::from_le_bytes(block[8..].try_into().unwrap());
        for &t in &table[..34] {
            b = t ^ a.wrapping_add(b.rotate_right(8));
            a = b ^ a.rotate_right(61);
        }
        out.extend_from_slice(&a.to_le_bytes());
        out.extend_from_slice(&b.to_le_bytes());
    }
    base64_encode(&out)
}

// ------------------------------------------------------------------ protobuf
#[derive(Default)]
pub(crate) struct Pb(pub(crate) Vec<u8>);

impl Pb {
    fn varint(&mut self, mut v: u64) {
        while v > 127 {
            self.0.push((v & 127) as u8 | 128);
            v >>= 7;
        }
        self.0.push(v as u8);
    }
    pub(crate) fn bytes(mut self, tag: u64, body: &[u8]) -> Self {
        if !body.is_empty() {
            self.varint(tag << 3 | 2);
            self.varint(body.len() as u64);
            self.0.extend_from_slice(body);
        }
        self
    }
    pub(crate) fn string(self, tag: u64, s: &str) -> Self {
        self.bytes(tag, s.as_bytes())
    }
    pub(crate) fn sint(mut self, tag: u64, v: i64) -> Self {
        self.varint(tag << 3);
        self.varint(((v << 1) ^ (v >> 63)) as u64);
        self
    }
    pub(crate) fn float(mut self, tag: u64, v: f32) -> Self {
        self.varint(tag << 3 | 5);
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }
}

// ------------------------------------------------------------------ medusa 用的自定义 AES
fn expand_aes(key: &[u8], word: usize) -> [[u8; 4]; 12] {
    expand_aes_with(key, AES_INIT_WORD[word], &medusa_sbox()[word * 256..(word + 1) * 256])
}

pub(crate) fn expand_aes_with(key: &[u8], init: u32, bx: &[u8]) -> [[u8; 4]; 12] {
    let initial = init.to_le_bytes();
    let mut e = [0u8; 48];
    for i in 0..16 {
        e[i] = initial[i % 4] ^ key[i];
    }
    let mut rounds: u32 = 8;
    for i in 4..12 {
        let at = 4 * (i - 1);
        let (mut a, mut b, mut c, mut d) = (e[at], e[at + 1], e[at + 2], e[at + 3]);
        if i & 3 == 0 {
            let t = ((init >> (rounds & 24)) as u8) ^ bx[b as usize];
            b = bx[c as usize];
            c = bx[d as usize];
            d = bx[a as usize];
            a = t;
        }
        rounds = rounds.wrapping_add(2);
        e[at + 4] = a ^ e[at - 12];
        e[at + 5] = b ^ e[at - 11];
        e[at + 6] = c ^ e[at - 10];
        e[at + 7] = d ^ e[at - 9];
    }
    std::array::from_fn(|i| [e[i * 4], e[i * 4 + 1], e[i * 4 + 2], e[i * 4 + 3]])
}

type State = [[u8; 4]; 4];

fn add_con(state: &mut State, keys: &[[u8; 4]], con2: &[usize; 4]) {
    for i in 0..4 {
        for j in 0..4 {
            state[i][j] ^= keys[i][con2[j]];
        }
    }
}

fn aes_sub(bx: &[u8], state: &mut State, con2: &[usize; 4]) {
    for row in state.iter_mut() {
        for v in row.iter_mut() {
            *v = bx[*v as usize];
        }
    }
    let old = *state;
    for i in 0..4 {
        state[i] = old[con2[i]];
    }
}

fn aes_shift(order: &[usize; 16], state: &mut State) {
    let flat: Vec<u8> = state.iter().flatten().copied().collect();
    for i in 0..16 {
        state[i / 4][i % 4] = flat[order[i]];
    }
}

fn aes_shift_con(state: &mut State, con2: &[usize; 4]) {
    let old = *state;
    for i in 0..4 {
        for j in 0..4 {
            state[i][j] = old[i][con2[j]];
        }
    }
}

fn xt(x: u8) -> u8 {
    let v = x << 1;
    if x & 128 != 0 {
        v ^ 0x1B
    } else {
        v
    }
}

fn mix_columns(s: &mut State) {
    for i in 0..4 {
        let t = s[0][i] ^ s[1][i] ^ s[2][i] ^ s[3][i];
        let u = s[0][i];
        s[0][i] ^= t ^ xt(s[0][i] ^ s[1][i]);
        s[1][i] ^= t ^ xt(s[1][i] ^ s[2][i]);
        s[2][i] ^= t ^ xt(s[2][i] ^ s[3][i]);
        s[3][i] ^= t ^ xt(s[3][i] ^ u);
    }
}

pub(crate) fn aes_block(
    bx: &[u8],
    con2: &[usize; 4],
    order: &[usize; 16],
    keys: &[[u8; 4]; 12],
    value: &[u8],
) -> [u8; 16] {
    let mut state: State = std::array::from_fn(|i| std::array::from_fn(|j| value[i * 4 + j]));
    add_con(&mut state, &keys[0..4], con2);
    for i in 1..=2 {
        aes_sub(bx, &mut state, con2);
        aes_shift(order, &mut state);
        if i == 1 {
            aes_shift_con(&mut state, con2);
            mix_columns(&mut state);
        }
        add_con(&mut state, &keys[i * 4..i * 4 + 4], con2);
    }
    for i in 0..4 {
        for j in 0..4 {
            state[i][j] ^= keys[4 + i][j];
        }
    }
    std::array::from_fn(|k| state[k / 4][k % 4])
}

fn medusa_encrypt(data: &[u8], khronos: u32) -> Vec<u8> {
    let mut src = data.to_vec();
    let mut plaintext = [0u8; 32];
    for i in 0..31 {
        let s = &src[i * 8..i * 8 + 8];
        plaintext[i] = ((s[0] >> 4) & 2)
            | (s[1] & 64)
            | ((s[2] >> 2) & 1)
            | ((s[3] << 3) & 128)
            | ((s[4] >> 1) & 4)
            | ((s[5] << 3) & 16)
            | ((s[6] << 5) & 32)
            | ((s[7] >> 4) & 8);
    }
    plaintext[31] = 1;

    let word = (khronos & 3) as usize;
    let bx = &medusa_sbox()[word * 256..(word + 1) * 256];
    let keys = expand_aes(&hex_bytes(MEDUSA_AES_KEY_HEX), word);
    let mut previous = hex_bytes(MEDUSA_AES_IV_HEX);
    let mut blocks = Vec::with_capacity(32);
    for off in [0, 16] {
        let input: Vec<u8> = (0..16).map(|i| plaintext[off + i] ^ previous[i]).collect();
        let value = aes_block(bx, &AES_CON2[word], &AES_ORDER[word], &keys, &input);
        blocks.extend_from_slice(&value);
        previous = value.to_vec();
    }

    for i in 0..31 {
        let at = i * 8;
        let k = blocks[i];
        src[at] = (src[at] & 0xDF) | ((k << 4) & 32);
        src[at + 1] = (src[at + 1] & 0xBF) | (k & 64);
        src[at + 2] = (src[at + 2] & 0xFB) | ((k << 2) & 4);
        src[at + 3] = (src[at + 3] & 0xEF) | ((k >> 3) & 16);
        src[at + 4] = (src[at + 4] & 0xF7) | (k.wrapping_add(k) & 8);
        src[at + 5] = (src[at + 5] & 0xFD) | ((k >> 3) & 2);
        src[at + 6] = (src[at + 6] & 0xFE) | ((k >> 5) & 1);
        src[at + 7] = (src[at + 7] & 0x7F) | ((k << 4) & 128);
    }
    let mut out = vec![blocks[31]];
    out.extend(src);
    out
}

// ------------------------------------------------------------------ f13 哈希
pub(crate) fn expand_words(data: &[u8]) -> Vec<u32> {
    let mut di: Vec<u32> = data
        .chunks_exact(4)
        .map(|c| u32::from_be_bytes(c.try_into().unwrap()))
        .collect();
    let mut di0 = di[0];
    for i in 0..112 {
        let (di1, di14) = (di[i + 1], di[i + 14]);
        let r1 = di1.rotate_left(14) ^ di1.rotate_left(25) ^ (di1 >> 3);
        let r2 = di14.rotate_left(13) ^ di14.rotate_left(15) ^ (di14 >> 10);
        di.push(
            di0.wrapping_add(di[i + 9])
                .wrapping_add(r1)
                .wrapping_add(r2),
        );
        di0 = di1;
    }
    di
}

pub(crate) fn mix_rounds(mut s: Vec<u32>, r: &[u32; 11], di: &[u32], tt: &[u32], iv_v1: u32) -> Vec<u32> {
    let r: Vec<usize> = r.iter().map(|&v| v as usize).collect();
    for i in 0..r[0] as u32 {
        let base = iv_v1.wrapping_add(i);
        let w = di[(base & 127) as usize];
        let n1 = ((s[r[3]] ^ s[r[4]]) & s[r[1]]) ^ s[r[3]];
        let n2 = s[r[1]].rotate_left(26) ^ s[r[1]].rotate_left(21) ^ s[r[1]].rotate_left(7);
        let n4 = w
            .wrapping_add(n1)
            .wrapping_add(n2)
            .wrapping_add(tt[(base & 63) as usize])
            .wrapping_add(s[r[5]]);
        let n5 = s[r[2]].rotate_left(30) ^ s[r[2]].rotate_left(19) ^ s[r[2]].rotate_left(10);
        let n6 = (s[r[2]] & s[r[6]]) | ((s[r[2]] | s[r[6]]) & s[r[7]]);
        let n7 = n5.wrapping_add(n6);
        let old = s[r[9]];
        s.rotate_right(1);
        s[r[10]] = n7.wrapping_add(n4);
        s[r[8]] = old.wrapping_add(n4);
    }
    s
}

fn shifted_pad(seed: &[u32], shift: u32) -> Vec<u8> {
    seed.iter()
        .map(|&s| (((s | (s << 8)) >> shift) & 255) as u8)
        .collect()
}

fn branch0_f13(
    query_sm3: &[u8],
    body_md5: &[u8],
    ts: &[u8],
    khronos: u32,
    iv_v0: usize,
) -> Vec<u8> {
    let iv_v1 = BRANCH0_IV[iv_v0.min(BRANCH0_IV.len() - 1)];
    let count_v1 = iv_v1.wrapping_add(khronos).wrapping_add(1) & 255;
    let count_v2 = iv_v1.wrapping_add(khronos);
    let tt: Vec<u32> = BRANCH0_TT
        .iter()
        .map(|v| v.rotate_right(count_v1 & 31))
        .collect();
    let n0 = count_v2.wrapping_add(2) & 7;
    let mut data = [query_sm3, body_md5, ts].concat();
    data.extend(shifted_pad(&[0xFA, 0x45, 0x61, 0xD7], n0));
    data.extend(hex_bytes("00000000000001a0"));

    let di = expand_words(&data);
    let init: Vec<u32> = BRANCH0_INIT
        .iter()
        .map(|v| v.rotate_right(count_v2 & 31))
        .collect();
    let d = mix_rounds(init.clone(), &BRANCH0_ROUNDS[iv_v0], &di, &tt, iv_v1);
    let mut ret: Vec<u8> = (0..8)
        .flat_map(|i| d[i].wrapping_add(init[i]).to_be_bytes())
        .collect();
    for i in 0..16 {
        ret[i] ^= ret[16 + i];
    }
    let mut out = ret[..16].to_vec();
    out.extend_from_slice(&sum_md5(&ret[..16]).to_le_bytes());
    out
}

fn md5_v3_step(kind: u8, a: u32, b: u32, c: u32, d: u32, m: u32, shift: u32, k: u32) -> u32 {
    let f = match kind {
        0 => (b & c) | (!b & d),
        1 => (b & d) | (c & !d),
        2 => b ^ c ^ d,
        _ => c ^ (b | !d),
    };
    b.wrapping_add(
        a.wrapping_add(f)
            .wrapping_add(m)
            .wrapping_add(k)
            .rotate_left(shift),
    )
}

fn md5_sum_v3(message: &[u8], count_v2: u32, orders: &[u8], count_v1: u32) -> Vec<u8> {
    let sv: Vec<u32> = BRANCH2_SV
        .iter()
        .map(|v| v.rotate_right(count_v1 & 31))
        .collect();
    let start =
        [0x79E0F2FBu32, 0xC8B52570, 0xEBC2F8CD, 0x7C104D93].map(|v| v.rotate_right(count_v2 & 31));
    let end_count = count_v2.wrapping_add(6) & 255;
    let end =
        [0x19BE4866u32, 0xE85986B4, 0xE19B326E, 0x71D1D7D4].map(|v| v.rotate_right(end_count & 31));
    let m: Vec<u32> = message
        .chunks_exact(4)
        .take(16)
        .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
        .collect();
    let [mut a, mut b, mut c, mut d] = start;
    let rounds: [(u8, [u32; 4]); 4] = [
        (0, [7, 12, 17, 22]),
        (1, [5, 9, 14, 20]),
        (2, [4, 11, 16, 23]),
        (3, [6, 10, 15, 21]),
    ];
    for (round, (kind, shifts)) in rounds.iter().enumerate() {
        let offset = round * 16;
        for i in 0..16 {
            let w = m[orders[offset + i] as usize];
            let k = sv[offset + i];
            let sh = shifts[i & 3];
            match i & 3 {
                0 => a = md5_v3_step(*kind, a, b, c, d, w, sh, k),
                1 => d = md5_v3_step(*kind, d, a, b, c, w, sh, k),
                2 => c = md5_v3_step(*kind, c, d, a, b, w, sh, k),
                _ => b = md5_v3_step(*kind, b, c, d, a, w, sh, k),
            }
        }
    }
    let mut words = Vec::with_capacity(20);
    for (i, v) in [a, b, c, d].into_iter().enumerate() {
        words.extend_from_slice(&(start[i].wrapping_add(v) ^ end[i]).to_le_bytes());
    }
    let check = sum_md5(&words);
    words.extend_from_slice(&check.to_le_bytes());
    words
}

fn branch2_f13(iv: u32, query_sm3: &[u8], body_md5: &[u8], ts: &[u8], khronos: u32) -> Vec<u8> {
    let v = (iv & 13) * 86;
    let iv_v0 = (((v >> 15) & 255) + ((v >> 8) & 255)) as usize;
    const N1S: [u32; 5] = [0x8980F29B, 0xEB549C7F, 0xB08726DB, 0xD40CB5E6, 0xE8F559E4];
    let n1 = N1S[iv_v0.min(N1S.len() - 1)];
    let count_v1 = n1.wrapping_add(khronos).wrapping_add(1) & 255;
    let count_v2 = n1.wrapping_add(khronos);
    let shift = count_v2.wrapping_add(5) & 7;
    let mut data = [query_sm3, body_md5, ts].concat();
    data.extend(shifted_pad(
        &[0x84, 0x96, 0x77, 0x9D, 0xD4, 0x15, 0x0B, 0xF8],
        shift,
    ));
    data.extend(hex_bytes("a0010000"));
    let orders = hex_bytes(BRANCH2_ORDERS_HEX);
    let begin = iv_v0 << 6;
    md5_sum_v3(&data, count_v2, &orders[begin..begin + 64], count_v1)
}

fn hash_f13(query_sm3: &[u8], body_md5: &[u8], ts: &[u8], khronos: u32) -> Vec<u8> {
    let iv = get_iv(get_iv(get_iv(0x2023_0928, query_sm3), body_md5), ts);
    let low = iv & 15;
    let iv_v0 = (low * 171) >> 9;
    match low - iv_v0 * 3 {
        2 => branch2_f13(iv, query_sm3, body_md5, ts, khronos),
        0 => branch0_f13(query_sm3, body_md5, ts, khronos, iv_v0 as usize),
        _ => {
            let summed = [query_sm3, body_md5].concat();
            let mut out = [&query_sm3[..16], body_md5].concat();
            out.extend_from_slice(&sum_md5(&summed).to_le_bytes());
            out
        }
    }
}

// ------------------------------------------------------------------ x-medusa
pub(crate) fn xmxor(data: &[u8], key: &[u8]) -> Vec<u8> {
    let n = data.len();
    let mut e = vec![0u8; n];
    for i in 0..n {
        let at = (i * 4) & 28;
        let (d0, d1) = (key[at], key[at + 1]);
        let mut d2 = data[i].rotate_left(4).wrapping_add(d0);
        d2 = !d2 ^ d1;
        d2 = d2.rotate_left(3).wrapping_add(d1);
        d2 ^= d0;
        e[n - i - 1] = !d2;
    }
    let last = e[n - 1] ^ e[n - 2];
    let first = e[0];
    e[0] = (!last).wrapping_add(first);
    e[1] = (e[0] ^ e[n - 1] ^ 254).wrapping_add(e[1]);
    let shifted = e[1].rotate_left(3);
    let fix2 = last.wrapping_sub(first) ^ (shifted ^ 2);
    e[2] = e[2].wrapping_add(fix2);
    for i in 0..n - 4 {
        let temp = e[i + 2].rotate_left(3) ^ e[i + 1] ^ (i + 3) as u8;
        e[i + 3] = (!temp).wrapping_add(e[i + 3]);
    }
    e[n - 1] ^= e[n - 2];
    let sum = e[1..].iter().fold(0u32, |s, &v| s.wrapping_add(v as u32));
    e[0] = (e[0] ^ e[1]).wrapping_add(sum as u8);
    e
}

fn device_proto(device_id: &str) -> Vec<u8> {
    let t: i64 = 1728388016635;
    Pb::default()
        .sint(1, 1)
        .sint(2, 2)
        .string(3, APP_ID)
        .string(4, device_id)
        .string(5, "Ai6svO3PyrwDOUSmO6ZcResxu")
        .string(6, "!noperm!")
        .sint(7, -888888)
        .sint(8, -888888)
        .sint(9, 3)
        .sint(10, -888888)
        .string(11, "!notset!")
        .string(12, "Asia/Shanghai,8")
        .string(13, "zh_CN")
        .sint(14, 4)
        .float(16, 255.249_938_964_843_75)
        .float(17, 35.585_990_905_761_72)
        .float(18, 3.467_449_188_232_422)
        .float(19, 3.467_449_188_232_422)
        .float(20, 255.175_491_333_007_8)
        .float(21, 42.175_441_741_943_36)
        .string(22, "16")
        .sint(23, 41)
        .sint(24, 36)
        .sint(25, t)
        .sint(26, t)
        .sint(27, t)
        .sint(28, t + 2)
        .sint(29, -1)
        .string(30, "25053RT47C")
        .string(31, "Redmi")
        .string(32, "25053RT47C")
        .string(33, "25053RT47C")
        .string(34, "Xiaomi")
        .string(35, "Redmi")
        .string(36, "Redmi")
        .sint(38, 31)
        .0
}

fn x_medusa(
    query: &str,
    body: Option<&[u8]>,
    khronos: u32,
    device_id: &str,
    version_name: &str,
    ent: &Entropy,
) -> String {
    let body_md5 = body.map(md5).unwrap_or([0; 16]);
    let query_sm3 = sm3(query.as_bytes());
    let ts = khronos.to_le_bytes();
    let qbt = hash_f13(&query_sm3, &body_md5, &ts, khronos);
    let check = ((query_sm3[0] as u32 & 63) << 14) | 0x1800_0001 | ((qbt[0] as u32 & 63) << 8);

    let nested = Pb::default()
        .sint(1, 111)
        .sint(2, 10)
        .sint(3, 694367)
        .sint(5, 586952199)
        .0;
    let nested13 = Pb::default()
        .sint(1, ent.now_secs)
        .sint(2, -2)
        .sint(4, 200)
        .0;
    let env = Pb::default()
        .sint(1, ent.env_launch)
        .sint(2, 146331399)
        .sint(3, 146331396)
        .sint(5, 7)
        .string(6, "v04.06.04.03-bugfix")
        .sint(7, ent.env_pid)
        .bytes(12, &device_proto(device_id))
        .bytes(13, &nested13)
        .string(14, version_name)
        .0;
    let query_hash = sm3(&[query.as_bytes(), &body_md5, b"none"].concat());
    let fixed1 = hex_bytes("f7e85ffad7d7dc3bd62ac87057cf6118");
    let fixed2 = hex_bytes("4001000000000000");
    let message = Pb::default()
        .bytes(1, &fixed1)
        .sint(2, 3)
        .sint(3, ent.message_random as i64)
        .string(4, APP_ID)
        .string(5, device_id)
        .string(6, CHANNEL_ID)
        .string(7, version_name)
        .string(8, "v04.06.04-ml-android")
        .sint(9, 67503104)
        .bytes(10, &fixed2)
        .sint(12, khronos as i64)
        .bytes(13, &qbt)
        .bytes(14, &query_sm3[..6])
        .bytes(15, &nested)
        .string(16, "AXYQOS6n2m60x1fVZHIrH3iol")
        .sint(17, khronos as i64)
        .bytes(19, &query_hash)
        .string(20, "none")
        .sint(21, 312)
        .bytes(23, &env)
        .string(
            24,
            r#"{"cmr":16777216,"cmr2":16777216,"un_h":1879194040,"vpn":0,"kd":0,"fkd":3672518972,"pd":-1872573247,"dyn":"","do":0,"tk":true}"#,
        )
        .0;

    let r = ent.random;
    let (h, seed) = medusa_key(&hex_bytes(MEDUSA_SIGN_KEY_HEX), r);

    let mut transformed = fixed2.clone();
    transformed.extend(xmxor(&message, &h));
    transformed.reverse();
    for (i, v) in transformed.iter_mut().enumerate() {
        *v ^= seed[3 - (i & 3)];
    }

    let mut packed = vec![0x35];
    packed.extend_from_slice(&ent.packed_random.to_le_bytes());
    packed.extend_from_slice(&check.to_le_bytes());
    packed.extend(transformed);
    packed.extend_from_slice(&[(r >> 16) as u8, (r >> 24) as u8]);
    let encrypted = medusa_encrypt(&packed, khronos);

    let version = hex_bytes("03000000f7e85ffad7d7dc3bd62ac87057cf6118");
    let mut out: Vec<u8> = version
        .chunks_exact(4)
        .flat_map(|c| (u32::from_le_bytes(c.try_into().unwrap()) ^ khronos).to_le_bytes())
        .collect();
    out.extend_from_slice(&[r as u8, (r >> 8) as u8, 0, 1]);
    out.extend(encrypted);
    base64_encode(&out)
}

/// 密钥派生：SM3(sign_key ‖ r ‖ sign_key) 做异或表，r 再折出 4 字节种子
pub(crate) fn medusa_key(sign_key: &[u8], r: u32) -> ([u8; 32], [u8; 4]) {
    let h = sm3(&[sign_key, &r.to_le_bytes(), sign_key].concat());
    let d1 = (r >> 16) & 255;
    (h, (!((((d1 << 11) | (r >> 24)) ^ (d1 >> 5)) ^ d1)).to_le_bytes())
}

// ------------------------------------------------------------------ 组装
/// 签好的请求：query 是要原样拼到网址后面的查询串（已追加 ts、_rticket），headers 是签名头
pub struct Signed {
    pub query: String,
    pub headers: Vec<(String, String)>,
}

pub fn sign_with(
    pairs: &[(String, String)],
    now_ms: u64,
    device_id: &str,
    version_name: &str,
    body: Option<&[u8]>,
    mut ent: Entropy,
) -> Signed {
    let body_md5 = body.map(md5).unwrap_or([0; 16]);
    let (mut query, mut ticket, mut khronos) = (String::new(), 0u64, 0u32);
    // f13 落到分支 1 时签名不被接受：时间戳顺延 1ms 重签，最多 32 次
    for offset in 0..32 {
        ticket = now_ms + offset;
        khronos = (ticket / 1000) as u32;
        let mut with_ticket = pairs.to_vec();
        with_ticket.push(("ts".into(), khronos.to_string()));
        with_ticket.push(("_rticket".into(), ticket.to_string()));
        query = encode_query(&with_ticket);
        if branch_of(&sm3(query.as_bytes()), &body_md5, &khronos.to_le_bytes()) != 1 {
            break;
        }
    }
    if ent.now_secs == 0 {
        ent.now_secs = khronos as i64;
    }

    let mut headers: Vec<(String, String)> = [
        (
            "Accept",
            "application/json; charset=utf-8,application/x-protobuf".to_string(),
        ),
        ("x-xs-from-web", "0".into()),
        ("x-ss-req-ticket", ticket.to_string()),
        ("x-tt-request-tag", "t=0;n=0".into()),
        ("sdk-version", "2".into()),
        ("passport-sdk-version", "50561".into()),
        ("x-vc-bdturing-sdk-version", "3.7.2.cn".into()),
        ("x-khronos", khronos.to_string()),
        ("x-ladon", base64_encode(&khronos.to_be_bytes())),
        ("x-argus", base64_encode(&khronos.to_le_bytes())),
        (
            "x-gorgon",
            x_gorgon(&query, body, khronos, ent.gorgon_random),
        ),
        ("x-helios", x_helios(khronos, ent.helios_random)),
        (
            "x-medusa",
            x_medusa(&query, body, khronos, device_id, version_name, &ent),
        ),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    if let Some(b) = body {
        headers.push((
            "Content-Type".into(),
            "application/json; charset=UTF-8".into(),
        ));
        headers.push(("x-ss-stub".into(), hex::encode_upper(md5(b))));
    }
    Signed { query, headers }
}

pub fn sign(
    pairs: &[(String, String)],
    device_id: &str,
    version_name: &str,
    body: Option<&[u8]>,
) -> Signed {
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    sign_with(
        pairs,
        now_ms,
        device_id,
        version_name,
        body,
        Entropy::draw(now_ms),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// 向量由参考实现在固定时间戳与随机量下生成，覆盖 f13 分支 0/2、有无请求体
    #[test]
    fn 签名与参考实现逐字一致() {
        let vectors: Vec<Value> = serde_json::from_str(include_str!("testdata/appsign_vectors.json")).unwrap();
        let pairs: Vec<(String, String)> = [
            ("iid", "2196144468534816"),
            ("device_id", "2196144468530720"),
            ("aid", "1967"),
            ("cdid", "b99edba5-a4de-42d7-bf85-8c017c557875"),
            ("item_id", "7647057709778387518"),
            ("x y", "中文*~'()!"),
        ]
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        let ent = Entropy {
            env_launch: 107,
            env_pid: 11234,
            now_secs: 0,
            message_random: 0x9a3b1c2d,
            random: 0x12345678,
            packed_random: 0xdeadbeef,
            gorgon_random: 0xbeef,
            helios_random: 0xcafebeef,
        };
        let mut branches = std::collections::HashSet::new();
        for v in &vectors {
            let body = v["body"].as_str().map(str::as_bytes);
            let s = sign_with(&pairs, v["now"].as_u64().unwrap(), "2196144468530720", "6.1.7.32", body, ent);
            assert_eq!(s.query, v["query"].as_str().unwrap());
            let want = v["headers"].as_object().unwrap();
            for (k, w) in want {
                let w = w.as_str().unwrap();
                if w.is_empty() {
                    continue;
                }
                let got = s.headers.iter().find(|(hk, _)| hk == k).map(|(_, hv)| hv.as_str());
                assert_eq!(got, Some(w), "{k} 不一致（now={}）", v["now"]);
            }
            branches.insert(v["branch"].as_u64().unwrap());
        }
        assert!(branches.contains(&0) && branches.contains(&2));
    }
}
