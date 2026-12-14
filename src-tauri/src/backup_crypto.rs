//! Criptografia opcional do arquivo de backup exportado, com senha.
//!
//! Nada inventado: chave derivada com Argon2id (crate `argon2`) e conteúdo
//! cifrado com ChaCha20-Poly1305 no modo STREAM (crate `chacha20poly1305`,
//! construção `aead::stream::StreamBE32`), em blocos de 64 KiB autenticados,
//! com o cabeçalho inteiro como dado associado. Sal e nonce aleatórios do
//! sistema operacional. Qualquer alteração, bloco faltando ou senha errada
//! falha na autenticação. A senha nunca é gravada nem registrada.
//!
//! Formato v1: `SCOUTENC` | versão (1 byte) | m_cost, t_cost, p_cost (u32 LE)
//! | sal (16) | nonce (7) | blocos cifrados (64 KiB + 16 de tag; o último menor).

use std::io::{Read, Write};
use std::path::Path;

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::stream::{DecryptorBE32, EncryptorBE32};
use chacha20poly1305::aead::{rand_core::RngCore, OsRng, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, KeyInit};

pub const MAGIC: &[u8; 8] = b"SCOUTENC";
const VERSION: u8 = 1;
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 7;
const HEADER_LEN: usize = 8 + 1 + 12 + SALT_LEN + NONCE_LEN;
const CHUNK: usize = 64 * 1024;
const TAG: usize = 16;
pub const MIN_PASSWORD_CHARS: usize = 8;

/// Custo padrão: 64 MiB de memória, 3 passagens (perfil recomendado para
/// uso interativo). Lidos do cabeçalho na volta, com teto para não travar.
const M_COST: u32 = 64 * 1024;
const T_COST: u32 = 3;
const P_COST: u32 = 1;
const MAX_M_COST: u32 = 1024 * 1024;
const MAX_T_COST: u32 = 10;
const MAX_P_COST: u32 = 8;

#[derive(Debug, thiserror::Error)]
pub enum CryptoError {
    #[error("A senha precisa ter pelo menos {MIN_PASSWORD_CHARS} caracteres.")]
    WeakPassword,
    #[error("Senha incorreta ou arquivo danificado.")]
    WrongPasswordOrCorrupted,
    #[error("O arquivo protegido não é de um formato conhecido.")]
    UnknownFormat,
    #[error("Não foi possível ler ou gravar o arquivo.")]
    Io(#[from] std::io::Error),
}

pub fn validate_password(password: &str) -> Result<(), CryptoError> {
    if password.chars().count() < MIN_PASSWORD_CHARS {
        return Err(CryptoError::WeakPassword);
    }
    Ok(())
}

/// `true` quando o arquivo começa com o cabeçalho de backup protegido.
pub fn is_encrypted(path: &Path) -> std::io::Result<bool> {
    let mut file = std::fs::File::open(path)?;
    let mut magic = [0_u8; 8];
    match file.read_exact(&mut magic) {
        Ok(()) => Ok(&magic == MAGIC),
        Err(error) if error.kind() == std::io::ErrorKind::UnexpectedEof => Ok(false),
        Err(error) => Err(error),
    }
}

fn derive_key(
    password: &str,
    salt: &[u8],
    m_cost: u32,
    t_cost: u32,
    p_cost: u32,
) -> Result<Key, CryptoError> {
    let params =
        Params::new(m_cost, t_cost, p_cost, Some(32)).map_err(|_| CryptoError::UnknownFormat)?;
    let mut key = Key::default();
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|_| CryptoError::UnknownFormat)?;
    Ok(key)
}

/// Lê até encher `buffer` ou acabar o arquivo; devolve quantos bytes leu.
fn fill(reader: &mut impl Read, buffer: &mut [u8]) -> std::io::Result<usize> {
    let mut filled = 0;
    while filled < buffer.len() {
        let read = reader.read(&mut buffer[filled..])?;
        if read == 0 {
            break;
        }
        filled += read;
    }
    Ok(filled)
}

pub fn encrypt_file(source: &Path, destination: &Path, password: &str) -> Result<(), CryptoError> {
    encrypt_with(source, destination, password, (M_COST, T_COST, P_COST))
}

fn encrypt_with(
    source: &Path,
    destination: &Path,
    password: &str,
    (m_cost, t_cost, p_cost): (u32, u32, u32),
) -> Result<(), CryptoError> {
    validate_password(password)?;
    let mut salt = [0_u8; SALT_LEN];
    let mut nonce = [0_u8; NONCE_LEN];
    OsRng.fill_bytes(&mut salt);
    OsRng.fill_bytes(&mut nonce);

    let mut header = Vec::with_capacity(HEADER_LEN);
    header.extend_from_slice(MAGIC);
    header.push(VERSION);
    for value in [m_cost, t_cost, p_cost] {
        header.extend_from_slice(&value.to_le_bytes());
    }
    header.extend_from_slice(&salt);
    header.extend_from_slice(&nonce);

    let key = derive_key(password, &salt, m_cost, t_cost, p_cost)?;
    let mut encryptor = EncryptorBE32::from_aead(ChaCha20Poly1305::new(&key), (&nonce).into());

    let mut input = std::io::BufReader::new(std::fs::File::open(source)?);
    let mut output = std::io::BufWriter::new(std::fs::File::create(destination)?);
    output.write_all(&header)?;

    let mut current = vec![0_u8; CHUNK];
    let mut next = vec![0_u8; CHUNK];
    let mut current_len = fill(&mut input, &mut current)?;
    loop {
        let next_len = if current_len == CHUNK {
            fill(&mut input, &mut next)?
        } else {
            0
        };
        let payload = Payload {
            msg: &current[..current_len],
            aad: &header,
        };
        if next_len == 0 {
            let sealed = encryptor
                .encrypt_last(payload)
                .map_err(|_| CryptoError::UnknownFormat)?;
            output.write_all(&sealed)?;
            break;
        }
        let sealed = encryptor
            .encrypt_next(payload)
            .map_err(|_| CryptoError::UnknownFormat)?;
        output.write_all(&sealed)?;
        std::mem::swap(&mut current, &mut next);
        current_len = next_len;
    }
    let file = output.into_inner().map_err(|error| error.into_error())?;
    file.sync_all()?;
    Ok(())
}

/// Decifra para `destination`. Em qualquer falha o arquivo de saída é apagado.
pub fn decrypt_file(source: &Path, destination: &Path, password: &str) -> Result<(), CryptoError> {
    let result = decrypt_inner(source, destination, password);
    if result.is_err() {
        let _ = std::fs::remove_file(destination);
    }
    result
}

fn decrypt_inner(source: &Path, destination: &Path, password: &str) -> Result<(), CryptoError> {
    let mut input = std::io::BufReader::new(std::fs::File::open(source)?);
    let mut header = [0_u8; HEADER_LEN];
    if fill(&mut input, &mut header)? != HEADER_LEN || &header[..8] != MAGIC {
        return Err(CryptoError::UnknownFormat);
    }
    if header[8] != VERSION {
        return Err(CryptoError::UnknownFormat);
    }
    let read_u32 = |offset: usize| {
        u32::from_le_bytes([
            header[offset],
            header[offset + 1],
            header[offset + 2],
            header[offset + 3],
        ])
    };
    let (m_cost, t_cost, p_cost) = (read_u32(9), read_u32(13), read_u32(17));
    if m_cost > MAX_M_COST || t_cost > MAX_T_COST || p_cost > MAX_P_COST {
        return Err(CryptoError::UnknownFormat);
    }
    let salt = &header[21..21 + SALT_LEN];
    let nonce = &header[21 + SALT_LEN..HEADER_LEN];
    let key = derive_key(password, salt, m_cost, t_cost, p_cost)?;
    let mut decryptor = DecryptorBE32::from_aead(ChaCha20Poly1305::new(&key), nonce.into());

    let mut output = std::io::BufWriter::new(std::fs::File::create(destination)?);
    let mut current = vec![0_u8; CHUNK + TAG];
    let mut next = vec![0_u8; CHUNK + TAG];
    let mut current_len = fill(&mut input, &mut current)?;
    loop {
        let next_len = if current_len == CHUNK + TAG {
            fill(&mut input, &mut next)?
        } else {
            0
        };
        let payload = Payload {
            msg: &current[..current_len],
            aad: &header,
        };
        if next_len == 0 {
            let plain = decryptor
                .decrypt_last(payload)
                .map_err(|_| CryptoError::WrongPasswordOrCorrupted)?;
            output.write_all(&plain)?;
            break;
        }
        let plain = decryptor
            .decrypt_next(payload)
            .map_err(|_| CryptoError::WrongPasswordOrCorrupted)?;
        output.write_all(&plain)?;
        std::mem::swap(&mut current, &mut next);
        current_len = next_len;
    }
    let file = output.into_inner().map_err(|error| error.into_error())?;
    file.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAST: (u32, u32, u32) = (64, 1, 1);

    fn round_trip(size: usize) {
        let dir = tempfile::tempdir().unwrap();
        let plain: Vec<u8> = (0..size).map(|index| (index * 31 % 251) as u8).collect();
        let source = dir.path().join("plain.bin");
        let sealed = dir.path().join("sealed.bin");
        let opened = dir.path().join("opened.bin");
        std::fs::write(&source, &plain).unwrap();
        encrypt_with(&source, &sealed, "senha forte 123", FAST).unwrap();
        assert!(is_encrypted(&sealed).unwrap());
        assert!(!is_encrypted(&source).unwrap());
        let raw = std::fs::read(&sealed).unwrap();
        if size >= 32 {
            assert!(!raw.windows(32).any(|window| window == &plain[..32]));
        }
        decrypt_file(&sealed, &opened, "senha forte 123").unwrap();
        assert_eq!(std::fs::read(&opened).unwrap(), plain, "size {size}");
    }

    #[test]
    fn round_trips_on_chunk_boundaries() {
        for size in [0, 1, CHUNK - 1, CHUNK, CHUNK + 1, 2 * CHUNK, 3 * CHUNK + 17] {
            round_trip(size);
        }
    }

    #[test]
    fn wrong_password_tampering_and_truncation_fail() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("plain.bin");
        let sealed = dir.path().join("sealed.bin");
        let opened = dir.path().join("opened.bin");
        std::fs::write(&source, vec![7_u8; 2 * CHUNK + 5]).unwrap();
        encrypt_with(&source, &sealed, "senha forte 123", FAST).unwrap();

        let wrong = decrypt_file(&sealed, &opened, "outra senha 123");
        assert!(matches!(wrong, Err(CryptoError::WrongPasswordOrCorrupted)));
        assert!(!opened.exists(), "nada decifrado fica no disco");

        let original = std::fs::read(&sealed).unwrap();
        let tampered_path = dir.path().join("tampered.bin");
        let mut tampered = original.clone();
        tampered[HEADER_LEN + 10] ^= 1;
        std::fs::write(&tampered_path, &tampered).unwrap();
        assert!(decrypt_file(&tampered_path, &opened, "senha forte 123").is_err());

        // Trocar o custo no cabeçalho também falha (cabeçalho autenticado).
        let mut header_edit = original.clone();
        header_edit[13] = 2;
        std::fs::write(&tampered_path, &header_edit).unwrap();
        assert!(decrypt_file(&tampered_path, &opened, "senha forte 123").is_err());

        // Cortar o último bloco não passa como arquivo completo.
        let truncated = &original[..HEADER_LEN + CHUNK + TAG];
        std::fs::write(&tampered_path, truncated).unwrap();
        assert!(decrypt_file(&tampered_path, &opened, "senha forte 123").is_err());

        assert!(matches!(
            encrypt_with(&source, &sealed, "curta", FAST),
            Err(CryptoError::WeakPassword)
        ));
    }
}
