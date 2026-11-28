//! `wprs vectors <function>`: replay oracle vectors read as JSON lines from
//! stdin and write one JSON result per line to stdout.
//!
//! To add a vector, add one line to `VECTORS` (keep it next to related names)
//! and, if it needs more than a call, a small function below the table.

use serde_json::{Value as Json, json};
use std::error::Error;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Replay = fn(&str, Json) -> Result<Json>;

/// Every replayable function, by the name the oracle script passes.
const VECTORS: &[(&str, Replay)] = &[
    // wp-admin/includes/class-ftp.php
    ("ftp_base::SendMSG", ftp),
    ("ftp_base::SetType", ftp),
    ("ftp_base::_settype", ftp),
    ("ftp_base::Passive", ftp),
    ("ftp_base::SetTimeout", ftp),
    ("ftp_base::quit", ftp),
    ("ftp_base::login", ftp),
    ("ftp_base::pwd", ftp),
    ("ftp_base::cdup", ftp),
    ("ftp_base::chdir", ftp),
    ("ftp_base::rmdir", ftp),
    ("ftp_base::mkdir", ftp),
    ("ftp_base::rename", ftp),
    ("ftp_base::filesize", ftp),
    ("ftp_base::abort", ftp),
    ("ftp_base::systype", ftp),
    ("ftp_base::delete", ftp),
    ("ftp_base::site", ftp),
    ("ftp_base::chmod", ftp),
    ("ftp_base::restore", ftp),
    ("ftp_base::features", ftp),
    ("ftp_base::rawlist", ftp),
    ("ftp_base::nlist", ftp),
    ("ftp_base::is_exists", ftp),
    ("ftp_base::file_exists", ftp),
    ("ftp_base::_checkCode", ftp),
    ("ftp_base::_list", ftp),
    ("ftp_base::PushError", ftp),
    ("ftp_base::PopError", ftp),
    ("ftp_base::__construct", ftp_ext),
    ("ftp_base::ftp_base", ftp_ext),
    ("ftp_base::SetUmask", ftp_ext),
    ("ftp_base::SetServer", ftp_ext),
    ("ftp_base::connect", ftp_ext),
    ("ftp_base::parselisting", ftp_ext),
    ("ftp_base::mdtm", ftp_ext),
    ("ftp_base::fget", ftp_ext),
    ("ftp_base::get", ftp_ext),
    ("ftp_base::fput", ftp_ext),
    ("ftp_base::put", ftp_ext),
    ("ftp_base::mput", ftp_ext),
    ("ftp_base::mget", ftp_ext),
    ("ftp_base::mdel", ftp_ext),
    ("ftp_base::mmkdir", ftp_ext),
    ("ftp_base::dirlist", ftp_ext),
    ("ftp_base::glob_regexp", ftp_ext),
    ("ftp_base::glob_pattern_match", ftp_ext),
    ("ftp_base::glob", ftp_ext),
    ("ftp_pure::__construct", ftp_ext),
    ("ftp_pure::_settimeout", ftp_ext),
    ("ftp_pure::_connect", ftp_ext),
    ("ftp_pure::_readmsg", ftp_ext),
    ("ftp_pure::_exec", ftp_ext),
    ("ftp_pure::_data_prepare", ftp_ext),
    ("ftp_pure::_data_read", ftp_ext),
    ("ftp_pure::_data_write", ftp_ext),
    ("ftp_pure::_data_write_block", ftp_ext),
    ("ftp_pure::_data_close", ftp_ext),
    ("ftp_pure::_quit", ftp_ext),
    ("ftp_sockets::__construct", ftp_ext),
    ("ftp_sockets::_settimeout", ftp_ext),
    ("ftp_sockets::_connect", ftp_ext),
    ("ftp_sockets::_readmsg", ftp_ext),
    ("ftp_sockets::_exec", ftp_ext),
    ("ftp_sockets::_data_prepare", ftp_ext),
    ("ftp_sockets::_data_read", ftp_ext),
    ("ftp_sockets::_data_write", ftp_ext),
    ("ftp_sockets::_data_write_block", ftp_ext),
    ("ftp_sockets::_data_close", ftp_ext),
    ("ftp_sockets::_quit", ftp_ext),
    // wp-includes/Requests (core, interfaces, Session)
    ("WpOrg\\Requests\\Capability", requests_ext),
    ("WpOrg\\Requests\\Auth::register", requests_ext),
    ("WpOrg\\Requests\\Proxy::register", requests_ext),
    ("WpOrg\\Requests\\HookManager::register", requests_ext),
    ("WpOrg\\Requests\\HookManager::dispatch", requests_ext),
    (
        "WpOrg\\Requests\\Auth\\Basic::curl_before_send",
        requests_ext,
    ),
    (
        "WpOrg\\Requests\\Proxy\\Http::curl_before_send",
        requests_ext,
    ),
    ("WpOrg\\Requests\\Autoload::register", requests_ext),
    ("WpOrg\\Requests\\Autoload::load", requests_ext),
    ("WpOrg\\Requests\\Requests::__construct", requests_ext),
    ("WpOrg\\Requests\\Requests::add_transport", requests_ext),
    (
        "WpOrg\\Requests\\Requests::get_transport_class",
        requests_ext,
    ),
    ("WpOrg\\Requests\\Requests::get_transport", requests_ext),
    ("WpOrg\\Requests\\Requests::has_capabilities", requests_ext),
    (
        "WpOrg\\Requests\\Requests::get_certificate_path",
        requests_ext,
    ),
    (
        "WpOrg\\Requests\\Requests::set_certificate_path",
        requests_ext,
    ),
    (
        "WpOrg\\Requests\\Requests::get_default_options",
        requests_ext,
    ),
    ("WpOrg\\Requests\\Requests::set_defaults", requests_ext),
    ("WpOrg\\Requests\\Requests::request", requests_ext),
    ("WpOrg\\Requests\\Requests::get", requests_ext),
    ("WpOrg\\Requests\\Requests::head", requests_ext),
    ("WpOrg\\Requests\\Requests::delete", requests_ext),
    ("WpOrg\\Requests\\Requests::trace", requests_ext),
    ("WpOrg\\Requests\\Requests::post", requests_ext),
    ("WpOrg\\Requests\\Requests::put", requests_ext),
    ("WpOrg\\Requests\\Requests::options", requests_ext),
    ("WpOrg\\Requests\\Requests::patch", requests_ext),
    ("WpOrg\\Requests\\Requests::parse_multiple", requests_ext),
    ("WpOrg\\Requests\\Requests::request_multiple", requests_ext),
    ("WpOrg\\Requests\\Session::request", requests_ext),
    ("WpOrg\\Requests\\Session::get", requests_ext),
    ("WpOrg\\Requests\\Session::head", requests_ext),
    ("WpOrg\\Requests\\Session::delete", requests_ext),
    ("WpOrg\\Requests\\Session::post", requests_ext),
    ("WpOrg\\Requests\\Session::put", requests_ext),
    ("WpOrg\\Requests\\Session::patch", requests_ext),
    ("WpOrg\\Requests\\Session::request_multiple", requests_ext),
    // wp-includes/Requests/src/Transport*
    ("WpOrg\\Requests\\Transport::test", requests_transport),
    ("WpOrg\\Requests\\Transport::request", requests_transport),
    (
        "WpOrg\\Requests\\Transport::request_multiple",
        requests_transport,
    ),
    (
        "WpOrg\\Requests\\Transport\\Curl::__construct",
        requests_transport,
    ),
    (
        "WpOrg\\Requests\\Transport\\Curl::__destruct",
        requests_transport,
    ),
    ("WpOrg\\Requests\\Transport\\Curl::test", requests_transport),
    (
        "WpOrg\\Requests\\Transport\\Curl::format_get",
        requests_transport,
    ),
    (
        "WpOrg\\Requests\\Transport\\Curl::get_expect_header",
        requests_transport,
    ),
    (
        "WpOrg\\Requests\\Transport\\Curl::stream_headers",
        requests_transport,
    ),
    (
        "WpOrg\\Requests\\Transport\\Curl::stream_body",
        requests_transport,
    ),
    (
        "WpOrg\\Requests\\Transport\\Curl::process_response",
        requests_transport,
    ),
    (
        "WpOrg\\Requests\\Transport\\Curl::setup_handle",
        requests_transport,
    ),
    (
        "WpOrg\\Requests\\Transport\\Curl::get_subrequest_handle",
        requests_transport,
    ),
    (
        "WpOrg\\Requests\\Transport\\Curl::request",
        requests_transport,
    ),
    (
        "WpOrg\\Requests\\Transport\\Curl::request_multiple",
        requests_transport,
    ),
    (
        "WpOrg\\Requests\\Transport\\Fsockopen::test",
        requests_transport,
    ),
    (
        "WpOrg\\Requests\\Transport\\Fsockopen::accept_encoding",
        requests_transport,
    ),
    (
        "WpOrg\\Requests\\Transport\\Fsockopen::format_get",
        requests_transport,
    ),
    (
        "WpOrg\\Requests\\Transport\\Fsockopen::connect_error_handler",
        requests_transport,
    ),
    (
        "WpOrg\\Requests\\Transport\\Fsockopen::verify_certificate_from_context",
        requests_transport,
    ),
    (
        "WpOrg\\Requests\\Transport\\Fsockopen::request",
        requests_transport,
    ),
    (
        "WpOrg\\Requests\\Transport\\Fsockopen::request_multiple",
        requests_transport,
    ),
    // wp-admin/includes/class-pclzip.php (core archive)
    ("PclZipUtilCopyBlock", pclzip_core),
    ("PclZipUtilRename", pclzip_core),
    ("PclZip::privDisableMagicQuotes", pclzip_core),
    ("PclZip::privSwapBackMagicQuotes", pclzip_core),
    ("PclZip::privOpenFd", pclzip_core),
    ("PclZip::privCloseFd", pclzip_core),
    ("PclZip::privDirCheck", pclzip_core),
    ("PclZip::privParseOptions", pclzip_core),
    ("PclZip::privFileDescrParseAtt", pclzip_core),
    ("PclZip::privFileDescrExpand", pclzip_core),
    ("PclZip::privWriteFileHeader", pclzip_core),
    ("PclZip::privWriteCentralFileHeader", pclzip_core),
    ("PclZip::privWriteCentralHeader", pclzip_core),
    ("PclZip::privReadFileHeader", pclzip_core),
    ("PclZip::privReadCentralFileHeader", pclzip_core),
    ("PclZip::privReadEndCentralDir", pclzip_core),
    ("PclZip::privCheckFormat", pclzip_core),
    ("PclZip::privCheckFileHeaders", pclzip_core),
    ("PclZip::privList", pclzip_core),
    ("PclZip::listContent", pclzip_core),
    ("PclZip::properties", pclzip_core),
    ("PclZip::privCreate", pclzip_core),
    ("PclZip::create", pclzip_core),
    // wp-admin/includes/class-pclzip.php (add, extract, delete, merge, duplicate)
    ("PclZip::privAddFileUsingTempFile", pclzip_ops),
    ("PclZip::privAddFile", pclzip_ops),
    ("PclZip::privAddFileList", pclzip_ops),
    ("PclZip::privAddList", pclzip_ops),
    ("PclZip::privAdd", pclzip_ops),
    ("PclZip::add", pclzip_ops),
    ("PclZip::privExtractFileUsingTempFile", pclzip_ops),
    ("PclZip::privExtractFileInOutput", pclzip_ops),
    ("PclZip::privExtractFileAsString", pclzip_ops),
    ("PclZip::privExtractFile", pclzip_ops),
    ("PclZip::privExtractByRule", pclzip_ops),
    ("PclZip::extract", pclzip_ops),
    ("PclZip::extractByIndex", pclzip_ops),
    ("PclZip::privDeleteByRule", pclzip_ops),
    ("PclZip::delete", pclzip_ops),
    ("PclZip::deleteByIndex", pclzip_ops),
    ("PclZip::privDuplicate", pclzip_ops),
    ("PclZip::duplicate", pclzip_ops),
    ("PclZip::privMerge", pclzip_ops),
    ("PclZip::merge", pclzip_ops),
    // wp-includes/sodium_compat
    ("ParagonIE_Sodium_Core_Util::abs", sodium),
    ("ParagonIE_Sodium_Core_Util::andStrings", sodium),
    ("ParagonIE_Sodium_Core_Util::bin2hex", sodium),
    ("ParagonIE_Sodium_Core_Util::bin2hexUpper", sodium),
    ("ParagonIE_Sodium_Core_Util::chrToInt", sodium),
    ("ParagonIE_Sodium_Core_Util::compare", sodium),
    ("ParagonIE_Sodium_Core_Util::declareScalarType", sodium),
    ("ParagonIE_Sodium_Core_Util::hashEquals", sodium),
    ("ParagonIE_Sodium_Core_Util::hash_update", sodium),
    ("ParagonIE_Sodium_Core_Util::hex2bin", sodium),
    ("ParagonIE_Sodium_Core_Util::intArrayToString", sodium),
    ("ParagonIE_Sodium_Core_Util::intToChr", sodium),
    ("ParagonIE_Sodium_Core_Util::isMbStringOverride", sodium),
    ("ParagonIE_Sodium_Core_Util::load64_le", sodium),
    ("ParagonIE_Sodium_Core_Util::load_3", sodium),
    ("ParagonIE_Sodium_Core_Util::load_4", sodium),
    ("ParagonIE_Sodium_Core_Util::memcmp", sodium),
    ("ParagonIE_Sodium_Core_Util::mul", sodium),
    ("ParagonIE_Sodium_Core_Util::numericTo64BitInteger", sodium),
    ("ParagonIE_Sodium_Core_Util::store32_le", sodium),
    ("ParagonIE_Sodium_Core_Util::store64_le", sodium),
    ("ParagonIE_Sodium_Core_Util::store_3", sodium),
    ("ParagonIE_Sodium_Core_Util::store_4", sodium),
    ("ParagonIE_Sodium_Core_Util::stringToIntArray", sodium),
    ("ParagonIE_Sodium_Core_Util::strlen", sodium),
    ("ParagonIE_Sodium_Core_Util::substr", sodium),
    ("ParagonIE_Sodium_Core_Util::verify_16", sodium),
    ("ParagonIE_Sodium_Core_Util::verify_32", sodium),
    ("ParagonIE_Sodium_Core_Util::xorStrings", sodium),
    ("ParagonIE_Sodium_Core_Base64_Original::encode", sodium),
    (
        "ParagonIE_Sodium_Core_Base64_Original::encodeUnpadded",
        sodium,
    ),
    ("ParagonIE_Sodium_Core_Base64_Original::doEncode", sodium),
    ("ParagonIE_Sodium_Core_Base64_Original::decode", sodium),
    (
        "ParagonIE_Sodium_Core_Base64_Original::decodeNoPadding",
        sodium,
    ),
    ("ParagonIE_Sodium_Core_Base64_Original::decode6Bits", sodium),
    ("ParagonIE_Sodium_Core_Base64_Original::encode6Bits", sodium),
    ("ParagonIE_Sodium_Core_Base64_UrlSafe::encode", sodium),
    (
        "ParagonIE_Sodium_Core_Base64_UrlSafe::encodeUnpadded",
        sodium,
    ),
    ("ParagonIE_Sodium_Core_Base64_UrlSafe::doEncode", sodium),
    ("ParagonIE_Sodium_Core_Base64_UrlSafe::decode", sodium),
    (
        "ParagonIE_Sodium_Core_Base64_UrlSafe::decodeNoPadding",
        sodium,
    ),
    ("ParagonIE_Sodium_Core_Base64_UrlSafe::decode6Bits", sodium),
    ("ParagonIE_Sodium_Core_Base64_UrlSafe::encode6Bits", sodium),
    ("ParagonIE_Sodium_Core_SipHash::add", sodium),
    ("ParagonIE_Sodium_Core_SipHash::rotl_64", sodium),
    ("ParagonIE_Sodium_Core_SipHash::sipRound", sodium),
    ("ParagonIE_Sodium_Core_SipHash::sipHash24", sodium),
    ("ParagonIE_Sodium_Core_Salsa20::core_salsa20", sodium),
    ("ParagonIE_Sodium_Core_Salsa20::salsa20", sodium),
    ("ParagonIE_Sodium_Core_Salsa20::salsa20_xor_ic", sodium),
    ("ParagonIE_Sodium_Core_Salsa20::salsa20_xor", sodium),
    ("ParagonIE_Sodium_Core_Salsa20::rotate", sodium),
    ("ParagonIE_Sodium_Core_HSalsa20::hsalsa20", sodium),
    ("ParagonIE_Sodium_Core_XSalsa20::xsalsa20", sodium),
    ("ParagonIE_Sodium_Core_XSalsa20::xsalsa20_xor", sodium),
    ("ParagonIE_Sodium_Core_ChaCha20_Ctx::__construct", sodium),
    ("ParagonIE_Sodium_Core_ChaCha20_Ctx::offsetSet", sodium),
    ("ParagonIE_Sodium_Core_ChaCha20_Ctx::offsetExists", sodium),
    ("ParagonIE_Sodium_Core_ChaCha20_Ctx::offsetUnset", sodium),
    ("ParagonIE_Sodium_Core_ChaCha20_Ctx::offsetGet", sodium),
    ("ParagonIE_Sodium_Core_ChaCha20_Ctx::initCounter", sodium),
    (
        "ParagonIE_Sodium_Core_ChaCha20_IetfCtx::__construct",
        sodium,
    ),
    ("ParagonIE_Sodium_Core_ChaCha20::rotate", sodium),
    ("ParagonIE_Sodium_Core_ChaCha20::quarterRound", sodium),
    ("ParagonIE_Sodium_Core_ChaCha20::encryptBytes", sodium),
    ("ParagonIE_Sodium_Core_ChaCha20::stream", sodium),
    ("ParagonIE_Sodium_Core_ChaCha20::ietfStream", sodium),
    ("ParagonIE_Sodium_Core_ChaCha20::ietfStreamXorIc", sodium),
    ("ParagonIE_Sodium_Core_ChaCha20::streamXorIc", sodium),
    ("ParagonIE_Sodium_Core_HChaCha20::hChaCha20", sodium),
    ("ParagonIE_Sodium_Core_HChaCha20::hChaCha20Bytes", sodium),
    ("ParagonIE_Sodium_Core_XChaCha20::stream", sodium),
    ("ParagonIE_Sodium_Core_XChaCha20::ietfStream", sodium),
    ("ParagonIE_Sodium_Core_XChaCha20::streamXorIc", sodium),
    ("ParagonIE_Sodium_Core_XChaCha20::ietfStreamXorIc", sodium),
    ("ParagonIE_Sodium_Core_Poly1305_State::__construct", sodium),
    ("ParagonIE_Sodium_Core_Poly1305_State::__destruct", sodium),
    ("ParagonIE_Sodium_Core_Poly1305_State::update", sodium),
    ("ParagonIE_Sodium_Core_Poly1305_State::blocks", sodium),
    ("ParagonIE_Sodium_Core_Poly1305_State::finish", sodium),
    ("ParagonIE_Sodium_Core_Poly1305::onetimeauth", sodium),
    ("ParagonIE_Sodium_Core_Poly1305::onetimeauth_verify", sodium),
    ("ParagonIE_Sodium_File::box", sodium),
    ("ParagonIE_Sodium_File::box_open", sodium),
    ("ParagonIE_Sodium_File::box_seal", sodium),
    ("ParagonIE_Sodium_File::box_seal_open", sodium),
    ("ParagonIE_Sodium_File::generichash", sodium),
    ("ParagonIE_Sodium_File::secretbox", sodium),
    ("ParagonIE_Sodium_File::secretbox_open", sodium),
    ("ParagonIE_Sodium_File::sign", sodium),
    ("ParagonIE_Sodium_File::verify", sodium),
    ("ParagonIE_Sodium_File::box_encrypt", sodium),
    ("ParagonIE_Sodium_File::box_decrypt", sodium),
    ("ParagonIE_Sodium_File::secretbox_encrypt", sodium),
    ("ParagonIE_Sodium_File::secretbox_decrypt", sodium),
    ("ParagonIE_Sodium_File::onetimeauth_verify", sodium),
    ("ParagonIE_Sodium_File::updateHashWithFile", sodium),
    ("ParagonIE_Sodium_File::sign_core32", sodium),
    ("ParagonIE_Sodium_File::verify_core32", sodium),
    ("ParagonIE_Sodium_File::secretbox_encrypt_core32", sodium),
    ("ParagonIE_Sodium_File::secretbox_decrypt_core32", sodium),
    ("ParagonIE_Sodium_File::onetimeauth_verify_core32", sodium),
    ("ParagonIE_Sodium_File::ftell", sodium),
    ("SplFixedArray::__construct", sodium),
    ("SplFixedArray::count", sodium),
    ("SplFixedArray::toArray", sodium),
    ("SplFixedArray::fromArray", sodium),
    ("SplFixedArray::getSize", sodium),
    ("SplFixedArray::setSize", sodium),
    ("SplFixedArray::offsetExists", sodium),
    ("SplFixedArray::offsetGet", sodium),
    ("SplFixedArray::offsetSet", sodium),
    ("SplFixedArray::offsetUnset", sodium),
    ("SplFixedArray::rewind", sodium),
    ("SplFixedArray::current", sodium),
    ("SplFixedArray::key", sodium),
    ("SplFixedArray::next", sodium),
    ("SplFixedArray::valid", sodium),
    ("SplFixedArray::__sleep", sodium),
    ("SplFixedArray::__wakeup", sodium),
    ("SplFixedArray::__serialize", sodium),
    ("SplFixedArray::__unserialize", sodium),
    ("ParagonIE_Sodium_Core_BLAKE2b::new64", sodium),
    ("ParagonIE_Sodium_Core_BLAKE2b::to64", sodium),
    ("ParagonIE_Sodium_Core_BLAKE2b::add64", sodium),
    ("ParagonIE_Sodium_Core_BLAKE2b::add364", sodium),
    ("ParagonIE_Sodium_Core_BLAKE2b::xor64", sodium),
    ("ParagonIE_Sodium_Core_BLAKE2b::rotr64", sodium),
    ("ParagonIE_Sodium_Core_BLAKE2b::flatten64", sodium),
    ("ParagonIE_Sodium_Core_BLAKE2b::load64", sodium),
    ("ParagonIE_Sodium_Core_BLAKE2b::store64", sodium),
    ("ParagonIE_Sodium_Core_BLAKE2b::pseudoConstructor", sodium),
    ("ParagonIE_Sodium_Core_BLAKE2b::context", sodium),
    ("ParagonIE_Sodium_Core_BLAKE2b::compress", sodium),
    ("ParagonIE_Sodium_Core_BLAKE2b::G", sodium),
    ("ParagonIE_Sodium_Core_BLAKE2b::increment_counter", sodium),
    ("ParagonIE_Sodium_Core_BLAKE2b::update", sodium),
    ("ParagonIE_Sodium_Core_BLAKE2b::finish", sodium),
    ("ParagonIE_Sodium_Core_BLAKE2b::init", sodium),
    (
        "ParagonIE_Sodium_Core_BLAKE2b::stringToSplFixedArray",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_BLAKE2b::SplFixedArrayToString",
        sodium,
    ),
    ("ParagonIE_Sodium_Core_BLAKE2b::contextToString", sodium),
    ("ParagonIE_Sodium_Core_BLAKE2b::stringToContext", sodium),
    (
        "ParagonIE_Sodium_Core_SecretStream_State::__construct",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_SecretStream_State::counterReset",
        sodium,
    ),
    ("ParagonIE_Sodium_Core_SecretStream_State::getKey", sodium),
    (
        "ParagonIE_Sodium_Core_SecretStream_State::getCounter",
        sodium,
    ),
    ("ParagonIE_Sodium_Core_SecretStream_State::getNonce", sodium),
    (
        "ParagonIE_Sodium_Core_SecretStream_State::getCombinedNonce",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_SecretStream_State::incrementCounter",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_SecretStream_State::needsRekey",
        sodium,
    ),
    ("ParagonIE_Sodium_Core_SecretStream_State::rekey", sodium),
    ("ParagonIE_Sodium_Core_SecretStream_State::xorNonce", sodium),
    (
        "ParagonIE_Sodium_Core_SecretStream_State::fromString",
        sodium,
    ),
    ("ParagonIE_Sodium_Core_SecretStream_State::toString", sodium),
    ("ParagonIE_Sodium_Core_AES_Block::__construct", sodium),
    ("ParagonIE_Sodium_Core_AES_Block::init", sodium),
    ("ParagonIE_Sodium_Core_AES_Block::fromArray", sodium),
    ("ParagonIE_Sodium_Core_AES_Block::offsetSet", sodium),
    ("ParagonIE_Sodium_Core_AES_Block::offsetExists", sodium),
    ("ParagonIE_Sodium_Core_AES_Block::offsetUnset", sodium),
    ("ParagonIE_Sodium_Core_AES_Block::offsetGet", sodium),
    ("ParagonIE_Sodium_Core_AES_Block::__debugInfo", sodium),
    ("ParagonIE_Sodium_Core_AES_Block::swapN", sodium),
    ("ParagonIE_Sodium_Core_AES_Block::swap2", sodium),
    ("ParagonIE_Sodium_Core_AES_Block::swap4", sodium),
    ("ParagonIE_Sodium_Core_AES_Block::swap8", sodium),
    ("ParagonIE_Sodium_Core_AES_Block::orthogonalize", sodium),
    ("ParagonIE_Sodium_Core_AES_Block::shiftRows", sodium),
    ("ParagonIE_Sodium_Core_AES_Block::rotr16", sodium),
    ("ParagonIE_Sodium_Core_AES_Block::mixColumns", sodium),
    ("ParagonIE_Sodium_Core_AES_Block::inverseMixColumns", sodium),
    ("ParagonIE_Sodium_Core_AES_Block::inverseShiftRows", sodium),
    ("ParagonIE_Sodium_Core_AES_KeySchedule::__construct", sodium),
    ("ParagonIE_Sodium_Core_AES_KeySchedule::get", sodium),
    (
        "ParagonIE_Sodium_Core_AES_KeySchedule::getNumRounds",
        sodium,
    ),
    ("ParagonIE_Sodium_Core_AES_KeySchedule::getRoundKey", sodium),
    ("ParagonIE_Sodium_Core_AES_KeySchedule::expand", sodium),
    ("ParagonIE_Sodium_Core_AEGIS128L::decrypt", sodium),
    ("ParagonIE_Sodium_Core_AEGIS128L::encrypt", sodium),
    ("ParagonIE_Sodium_Core_AEGIS128L::init", sodium),
    ("ParagonIE_Sodium_Core_AEGIS256::decrypt", sodium),
    ("ParagonIE_Sodium_Core_AEGIS256::encrypt", sodium),
    ("ParagonIE_Sodium_Core_AEGIS256::init", sodium),
    ("ParagonIE_Sodium_Core_AEGIS_State128L::__construct", sodium),
    ("ParagonIE_Sodium_Core_AEGIS_State128L::getState", sodium),
    (
        "ParagonIE_Sodium_Core_AEGIS_State128L::initForUnitTests",
        sodium,
    ),
    ("ParagonIE_Sodium_Core_AEGIS_State128L::init", sodium),
    ("ParagonIE_Sodium_Core_AEGIS_State128L::absorb", sodium),
    ("ParagonIE_Sodium_Core_AEGIS_State128L::dec", sodium),
    ("ParagonIE_Sodium_Core_AEGIS_State128L::decPartial", sodium),
    ("ParagonIE_Sodium_Core_AEGIS_State128L::enc", sodium),
    ("ParagonIE_Sodium_Core_AEGIS_State128L::finalize", sodium),
    ("ParagonIE_Sodium_Core_AEGIS_State128L::update", sodium),
    ("ParagonIE_Sodium_Core_AEGIS_State256::__construct", sodium),
    ("ParagonIE_Sodium_Core_AEGIS_State256::getState", sodium),
    (
        "ParagonIE_Sodium_Core_AEGIS_State256::initForUnitTests",
        sodium,
    ),
    ("ParagonIE_Sodium_Core_AEGIS_State256::init", sodium),
    ("ParagonIE_Sodium_Core_AEGIS_State256::absorb", sodium),
    ("ParagonIE_Sodium_Core_AEGIS_State256::dec", sodium),
    ("ParagonIE_Sodium_Core_AEGIS_State256::decPartial", sodium),
    ("ParagonIE_Sodium_Core_AEGIS_State256::enc", sodium),
    ("ParagonIE_Sodium_Core_AEGIS_State256::finalize", sodium),
    ("ParagonIE_Sodium_Core_AEGIS_State256::update", sodium),
    ("ParagonIE_Sodium_Core_Curve25519_Fe::__construct", sodium),
    ("ParagonIE_Sodium_Core_Curve25519_Fe::fromArray", sodium),
    ("ParagonIE_Sodium_Core_Curve25519_Fe::offsetSet", sodium),
    ("ParagonIE_Sodium_Core_Curve25519_Fe::offsetExists", sodium),
    ("ParagonIE_Sodium_Core_Curve25519_Fe::offsetUnset", sodium),
    ("ParagonIE_Sodium_Core_Curve25519_Fe::offsetGet", sodium),
    ("ParagonIE_Sodium_Core_Curve25519_Fe::__debugInfo", sodium),
    (
        "ParagonIE_Sodium_Core_Curve25519_Ge_P1p1::__construct",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_Curve25519_Ge_P2::__construct",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_Curve25519_Ge_P3::__construct",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_Curve25519_Ge_Cached::__construct",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_Curve25519_Ge_Precomp::__construct",
        sodium,
    ),
    ("ParagonIE_Sodium_Core_Curve25519::fe_0", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::fe_1", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::fe_add", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::fe_cmov", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::fe_copy", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::fe_frombytes", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::fe_tobytes", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::fe_isnegative", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::fe_isnonzero", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::fe_mul", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::fe_neg", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::fe_sq", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::fe_sq2", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::fe_invert", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::fe_pow22523", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::fe_sub", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::fe_normalize", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::ge_add", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::slide", sodium),
    (
        "ParagonIE_Sodium_Core_Curve25519::ge_frombytes_negate_vartime",
        sodium,
    ),
    ("ParagonIE_Sodium_Core_Curve25519::ge_madd", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::ge_msub", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::ge_p1p1_to_p2", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::ge_p1p1_to_p3", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::ge_p2_0", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::ge_p2_dbl", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::ge_p3_0", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::ge_p3_to_cached", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::ge_p3_to_p2", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::ge_p3_tobytes", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::ge_p3_dbl", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::ge_precomp_0", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::equal", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::negative", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::cmov", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::ge_cmov_cached", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::ge_cmov8_cached", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::ge_select", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::ge_sub", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::ge_tobytes", sodium),
    (
        "ParagonIE_Sodium_Core_Curve25519::ge_double_scalarmult_vartime",
        sodium,
    ),
    ("ParagonIE_Sodium_Core_Curve25519::ge_scalarmult", sodium),
    (
        "ParagonIE_Sodium_Core_Curve25519::ge_scalarmult_base",
        sodium,
    ),
    ("ParagonIE_Sodium_Core_Curve25519::sc_muladd", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::sc_reduce", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::ge_mul_l", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::sc25519_mul", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::sc25519_sq", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::sc25519_sqmul", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::sc25519_invert", sodium),
    ("ParagonIE_Sodium_Core_Curve25519::clamp", sodium),
    ("ParagonIE_Sodium_Core_X25519::fe_cswap", sodium),
    ("ParagonIE_Sodium_Core_X25519::fe_mul121666", sodium),
    (
        "ParagonIE_Sodium_Core_X25519::crypto_scalarmult_curve25519_ref10",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_X25519::edwards_to_montgomery",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_X25519::crypto_scalarmult_curve25519_ref10_base",
        sodium,
    ),
    ("ParagonIE_Sodium_Core_Ed25519::keypair", sodium),
    ("ParagonIE_Sodium_Core_Ed25519::seed_keypair", sodium),
    ("ParagonIE_Sodium_Core_Ed25519::secretkey", sodium),
    ("ParagonIE_Sodium_Core_Ed25519::publickey", sodium),
    (
        "ParagonIE_Sodium_Core_Ed25519::publickey_from_secretkey",
        sodium,
    ),
    ("ParagonIE_Sodium_Core_Ed25519::is_on_main_subgroup", sodium),
    ("ParagonIE_Sodium_Core_Ed25519::pk_to_curve25519", sodium),
    ("ParagonIE_Sodium_Core_Ed25519::sk_to_pk", sodium),
    ("ParagonIE_Sodium_Core_Ed25519::sign", sodium),
    ("ParagonIE_Sodium_Core_Ed25519::sign_open", sodium),
    ("ParagonIE_Sodium_Core_Ed25519::sign_detached", sodium),
    ("ParagonIE_Sodium_Core_Ed25519::verify_detached", sodium),
    ("ParagonIE_Sodium_Core_Ed25519::check_S_lt_L", sodium),
    ("ParagonIE_Sodium_Core_Ed25519::small_order", sodium),
    ("ParagonIE_Sodium_Core_Ed25519::scalar_complement", sodium),
    ("ParagonIE_Sodium_Core_Ed25519::scalar_random", sodium),
    ("ParagonIE_Sodium_Core_Ed25519::scalar_negate", sodium),
    ("ParagonIE_Sodium_Core_Ed25519::scalar_add", sodium),
    ("ParagonIE_Sodium_Core_Ed25519::scalar_sub", sodium),
    ("ParagonIE_Sodium_Core_Ristretto255::fe_cneg", sodium),
    ("ParagonIE_Sodium_Core_Ristretto255::fe_abs", sodium),
    ("ParagonIE_Sodium_Core_Ristretto255::fe_iszero", sodium),
    (
        "ParagonIE_Sodium_Core_Ristretto255::ristretto255_sqrt_ratio_m1",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_Ristretto255::ristretto255_point_is_canonical",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_Ristretto255::ristretto255_frombytes",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_Ristretto255::ristretto255_p3_tobytes",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_Ristretto255::ristretto255_elligator",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_Ristretto255::ristretto255_from_hash",
        sodium,
    ),
    ("ParagonIE_Sodium_Core_Ristretto255::is_valid_point", sodium),
    (
        "ParagonIE_Sodium_Core_Ristretto255::ristretto255_add",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_Ristretto255::ristretto255_sub",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_Ristretto255::h2c_string_to_hash_sha256",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_Ristretto255::h2c_string_to_hash_sha512",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_Ristretto255::h2c_string_to_hash",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_Ristretto255::_string_to_element",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_Ristretto255::ristretto255_random",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_Ristretto255::ristretto255_scalar_random",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_Ristretto255::ristretto255_scalar_complement",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_Ristretto255::ristretto255_scalar_invert",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_Ristretto255::ristretto255_scalar_negate",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_Ristretto255::ristretto255_scalar_add",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_Ristretto255::ristretto255_scalar_sub",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_Ristretto255::ristretto255_scalar_mul",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_Ristretto255::ristretto255_scalar_from_string",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_Ristretto255::ristretto255_scalar_reduce",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_Ristretto255::scalarmult_ristretto255",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core_Ristretto255::scalarmult_ristretto255_base",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Crypto::aead_chacha20poly1305_decrypt",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Crypto::aead_chacha20poly1305_encrypt",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Crypto::aead_chacha20poly1305_ietf_decrypt",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Crypto::aead_chacha20poly1305_ietf_encrypt",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Crypto::aead_xchacha20poly1305_ietf_decrypt",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Crypto::aead_xchacha20poly1305_ietf_encrypt",
        sodium,
    ),
    ("ParagonIE_Sodium_Crypto::auth", sodium),
    ("ParagonIE_Sodium_Crypto::auth_verify", sodium),
    ("ParagonIE_Sodium_Crypto::box", sodium),
    ("ParagonIE_Sodium_Crypto::box_seal", sodium),
    ("ParagonIE_Sodium_Crypto::box_seal_open", sodium),
    ("ParagonIE_Sodium_Crypto::box_beforenm", sodium),
    ("ParagonIE_Sodium_Crypto::box_keypair", sodium),
    ("ParagonIE_Sodium_Crypto::box_seed_keypair", sodium),
    (
        "ParagonIE_Sodium_Crypto::box_keypair_from_secretkey_and_publickey",
        sodium,
    ),
    ("ParagonIE_Sodium_Crypto::box_secretkey", sodium),
    ("ParagonIE_Sodium_Crypto::box_publickey", sodium),
    (
        "ParagonIE_Sodium_Crypto::box_publickey_from_secretkey",
        sodium,
    ),
    ("ParagonIE_Sodium_Crypto::box_open", sodium),
    ("ParagonIE_Sodium_Crypto::generichash", sodium),
    ("ParagonIE_Sodium_Crypto::generichash_final", sodium),
    ("ParagonIE_Sodium_Crypto::generichash_init", sodium),
    (
        "ParagonIE_Sodium_Crypto::generichash_init_salt_personal",
        sodium,
    ),
    ("ParagonIE_Sodium_Crypto::generichash_update", sodium),
    ("ParagonIE_Sodium_Crypto::keyExchange", sodium),
    ("ParagonIE_Sodium_Crypto::scalarmult", sodium),
    ("ParagonIE_Sodium_Crypto::scalarmult_base", sodium),
    ("ParagonIE_Sodium_Crypto::scalarmult_throw_if_zero", sodium),
    ("ParagonIE_Sodium_Crypto::secretbox", sodium),
    ("ParagonIE_Sodium_Crypto::secretbox_open", sodium),
    (
        "ParagonIE_Sodium_Crypto::secretbox_xchacha20poly1305",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Crypto::secretbox_xchacha20poly1305_open",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Crypto::secretstream_xchacha20poly1305_init_push",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Crypto::secretstream_xchacha20poly1305_init_pull",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Crypto::secretstream_xchacha20poly1305_push",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Crypto::secretstream_xchacha20poly1305_pull",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Crypto::secretstream_xchacha20poly1305_rekey",
        sodium,
    ),
    ("ParagonIE_Sodium_Crypto::sign_detached", sodium),
    ("ParagonIE_Sodium_Crypto::sign", sodium),
    ("ParagonIE_Sodium_Crypto::sign_open", sodium),
    ("ParagonIE_Sodium_Crypto::sign_verify_detached", sodium),
    ("ParagonIE_Sodium_Compat::add", sodium),
    ("ParagonIE_Sodium_Compat::base642bin", sodium),
    ("ParagonIE_Sodium_Compat::bin2base64", sodium),
    ("ParagonIE_Sodium_Compat::bin2hex", sodium),
    ("ParagonIE_Sodium_Compat::compare", sodium),
    (
        "ParagonIE_Sodium_Compat::crypto_aead_aegis128l_decrypt",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_aead_aegis128l_encrypt",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_aead_aegis128l_keygen",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_aead_aegis256_decrypt",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_aead_aegis256_encrypt",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_aead_aegis256_keygen",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_aead_aes256gcm_keygen",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_aead_chacha20poly1305_decrypt",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_aead_chacha20poly1305_encrypt",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_aead_chacha20poly1305_ietf_decrypt",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_aead_chacha20poly1305_keygen",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_aead_chacha20poly1305_ietf_encrypt",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_aead_chacha20poly1305_ietf_keygen",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_aead_xchacha20poly1305_ietf_decrypt",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_aead_xchacha20poly1305_ietf_encrypt",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_aead_xchacha20poly1305_ietf_keygen",
        sodium,
    ),
    ("ParagonIE_Sodium_Compat::crypto_auth", sodium),
    ("ParagonIE_Sodium_Compat::crypto_auth_keygen", sodium),
    ("ParagonIE_Sodium_Compat::crypto_auth_verify", sodium),
    ("ParagonIE_Sodium_Compat::crypto_box", sodium),
    ("ParagonIE_Sodium_Compat::crypto_box_seal", sodium),
    ("ParagonIE_Sodium_Compat::crypto_box_seal_open", sodium),
    ("ParagonIE_Sodium_Compat::crypto_box_keypair", sodium),
    (
        "ParagonIE_Sodium_Compat::crypto_box_keypair_from_secretkey_and_publickey",
        sodium,
    ),
    ("ParagonIE_Sodium_Compat::crypto_box_open", sodium),
    ("ParagonIE_Sodium_Compat::crypto_box_publickey", sodium),
    (
        "ParagonIE_Sodium_Compat::crypto_box_publickey_from_secretkey",
        sodium,
    ),
    ("ParagonIE_Sodium_Compat::crypto_box_secretkey", sodium),
    ("ParagonIE_Sodium_Compat::crypto_box_seed_keypair", sodium),
    ("ParagonIE_Sodium_Compat::crypto_generichash", sodium),
    ("ParagonIE_Sodium_Compat::crypto_generichash_final", sodium),
    ("ParagonIE_Sodium_Compat::crypto_generichash_init", sodium),
    (
        "ParagonIE_Sodium_Compat::crypto_generichash_init_salt_personal",
        sodium,
    ),
    ("ParagonIE_Sodium_Compat::crypto_generichash_update", sodium),
    ("ParagonIE_Sodium_Compat::crypto_generichash_keygen", sodium),
    (
        "ParagonIE_Sodium_Compat::crypto_kdf_derive_from_key",
        sodium,
    ),
    ("ParagonIE_Sodium_Compat::crypto_kdf_keygen", sodium),
    ("ParagonIE_Sodium_Compat::crypto_kx", sodium),
    ("ParagonIE_Sodium_Compat::crypto_kx_seed_keypair", sodium),
    ("ParagonIE_Sodium_Compat::crypto_kx_keypair", sodium),
    (
        "ParagonIE_Sodium_Compat::crypto_kx_client_session_keys",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_kx_server_session_keys",
        sodium,
    ),
    ("ParagonIE_Sodium_Compat::crypto_kx_secretkey", sodium),
    ("ParagonIE_Sodium_Compat::crypto_kx_publickey", sodium),
    ("ParagonIE_Sodium_Compat::crypto_pwhash", sodium),
    (
        "ParagonIE_Sodium_Compat::crypto_pwhash_is_available",
        sodium,
    ),
    ("ParagonIE_Sodium_Compat::crypto_pwhash_str", sodium),
    (
        "ParagonIE_Sodium_Compat::crypto_pwhash_str_needs_rehash",
        sodium,
    ),
    ("ParagonIE_Sodium_Compat::crypto_pwhash_str_verify", sodium),
    (
        "ParagonIE_Sodium_Compat::crypto_pwhash_scryptsalsa208sha256",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_pwhash_scryptsalsa208sha256_is_available",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_pwhash_scryptsalsa208sha256_str",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_pwhash_scryptsalsa208sha256_str_verify",
        sodium,
    ),
    ("ParagonIE_Sodium_Compat::crypto_scalarmult", sodium),
    ("ParagonIE_Sodium_Compat::crypto_scalarmult_base", sodium),
    ("ParagonIE_Sodium_Compat::crypto_secretbox", sodium),
    ("ParagonIE_Sodium_Compat::crypto_secretbox_open", sodium),
    ("ParagonIE_Sodium_Compat::crypto_secretbox_keygen", sodium),
    (
        "ParagonIE_Sodium_Compat::crypto_secretbox_xchacha20poly1305",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_secretbox_xchacha20poly1305_open",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_secretstream_xchacha20poly1305_init_push",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_secretstream_xchacha20poly1305_init_pull",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_secretstream_xchacha20poly1305_push",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_secretstream_xchacha20poly1305_pull",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_secretstream_xchacha20poly1305_keygen",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_secretstream_xchacha20poly1305_rekey",
        sodium,
    ),
    ("ParagonIE_Sodium_Compat::crypto_shorthash", sodium),
    ("ParagonIE_Sodium_Compat::crypto_shorthash_keygen", sodium),
    ("ParagonIE_Sodium_Compat::crypto_sign", sodium),
    ("ParagonIE_Sodium_Compat::crypto_sign_open", sodium),
    ("ParagonIE_Sodium_Compat::crypto_sign_keypair", sodium),
    (
        "ParagonIE_Sodium_Compat::crypto_sign_keypair_from_secretkey_and_publickey",
        sodium,
    ),
    ("ParagonIE_Sodium_Compat::crypto_sign_seed_keypair", sodium),
    ("ParagonIE_Sodium_Compat::crypto_sign_publickey", sodium),
    (
        "ParagonIE_Sodium_Compat::crypto_sign_publickey_from_secretkey",
        sodium,
    ),
    ("ParagonIE_Sodium_Compat::crypto_sign_secretkey", sodium),
    ("ParagonIE_Sodium_Compat::crypto_sign_detached", sodium),
    (
        "ParagonIE_Sodium_Compat::crypto_sign_verify_detached",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_sign_ed25519_pk_to_curve25519",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_sign_ed25519_sk_to_curve25519",
        sodium,
    ),
    ("ParagonIE_Sodium_Compat::crypto_stream", sodium),
    ("ParagonIE_Sodium_Compat::crypto_stream_xor", sodium),
    ("ParagonIE_Sodium_Compat::crypto_stream_keygen", sodium),
    ("ParagonIE_Sodium_Compat::crypto_stream_xchacha20", sodium),
    (
        "ParagonIE_Sodium_Compat::crypto_stream_xchacha20_xor",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_stream_xchacha20_xor_ic",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_stream_xchacha20_keygen",
        sodium,
    ),
    ("ParagonIE_Sodium_Compat::hex2bin", sodium),
    ("ParagonIE_Sodium_Compat::increment", sodium),
    ("ParagonIE_Sodium_Compat::is_zero", sodium),
    ("ParagonIE_Sodium_Compat::library_version_major", sodium),
    ("ParagonIE_Sodium_Compat::library_version_minor", sodium),
    ("ParagonIE_Sodium_Compat::memcmp", sodium),
    ("ParagonIE_Sodium_Compat::memzero", sodium),
    ("ParagonIE_Sodium_Compat::pad", sodium),
    ("ParagonIE_Sodium_Compat::unpad", sodium),
    ("ParagonIE_Sodium_Compat::polyfill_is_fast", sodium),
    ("ParagonIE_Sodium_Compat::randombytes_buf", sodium),
    ("ParagonIE_Sodium_Compat::randombytes_uniform", sodium),
    ("ParagonIE_Sodium_Compat::randombytes_random16", sodium),
    (
        "ParagonIE_Sodium_Compat::ristretto255_is_valid_point",
        sodium,
    ),
    ("ParagonIE_Sodium_Compat::ristretto255_add", sodium),
    ("ParagonIE_Sodium_Compat::ristretto255_sub", sodium),
    ("ParagonIE_Sodium_Compat::ristretto255_from_hash", sodium),
    ("ParagonIE_Sodium_Compat::ristretto255_random", sodium),
    (
        "ParagonIE_Sodium_Compat::ristretto255_scalar_random",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::ristretto255_scalar_invert",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::ristretto255_scalar_negate",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::ristretto255_scalar_complement",
        sodium,
    ),
    ("ParagonIE_Sodium_Compat::ristretto255_scalar_add", sodium),
    ("ParagonIE_Sodium_Compat::ristretto255_scalar_sub", sodium),
    ("ParagonIE_Sodium_Compat::ristretto255_scalar_mul", sodium),
    ("ParagonIE_Sodium_Compat::scalarmult_ristretto255", sodium),
    (
        "ParagonIE_Sodium_Compat::scalarmult_ristretto255_base",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::ristretto255_scalar_reduce",
        sodium,
    ),
    ("ParagonIE_Sodium_Compat::runtime_speed_test", sodium),
    ("ParagonIE_Sodium_Compat::sub", sodium),
    ("ParagonIE_Sodium_Compat::version_string", sodium),
    ("ParagonIE_Sodium_Compat::use_fallback", sodium),
    ("ParagonIE_Sodium_Compat::useNewSodiumAPI", sodium),
    ("sodium_add", sodium),
    ("sodium_base642bin", sodium),
    ("sodium_bin2base64", sodium),
    ("sodium_bin2hex", sodium),
    ("sodium_compare", sodium),
    ("sodium_crypto_aead_chacha20poly1305_decrypt", sodium),
    ("sodium_crypto_aead_chacha20poly1305_encrypt", sodium),
    ("sodium_crypto_aead_chacha20poly1305_keygen", sodium),
    ("sodium_crypto_aead_chacha20poly1305_ietf_decrypt", sodium),
    ("sodium_crypto_aead_chacha20poly1305_ietf_encrypt", sodium),
    ("sodium_crypto_aead_chacha20poly1305_ietf_keygen", sodium),
    ("sodium_crypto_aead_xchacha20poly1305_ietf_decrypt", sodium),
    ("sodium_crypto_aead_xchacha20poly1305_ietf_encrypt", sodium),
    ("sodium_crypto_aead_xchacha20poly1305_ietf_keygen", sodium),
    ("sodium_crypto_auth", sodium),
    ("sodium_crypto_auth_keygen", sodium),
    ("sodium_crypto_auth_verify", sodium),
    ("sodium_crypto_box", sodium),
    ("sodium_crypto_box_keypair", sodium),
    (
        "sodium_crypto_box_keypair_from_secretkey_and_publickey",
        sodium,
    ),
    ("sodium_crypto_box_open", sodium),
    ("sodium_crypto_box_publickey", sodium),
    ("sodium_crypto_box_publickey_from_secretkey", sodium),
    ("sodium_crypto_box_seal", sodium),
    ("sodium_crypto_box_seal_open", sodium),
    ("sodium_crypto_box_secretkey", sodium),
    ("sodium_crypto_box_seed_keypair", sodium),
    ("sodium_crypto_generichash", sodium),
    ("sodium_crypto_generichash_final", sodium),
    ("sodium_crypto_generichash_init", sodium),
    ("sodium_crypto_generichash_keygen", sodium),
    ("sodium_crypto_generichash_update", sodium),
    ("sodium_crypto_kdf_keygen", sodium),
    ("sodium_crypto_kdf_derive_from_key", sodium),
    ("sodium_crypto_kx", sodium),
    ("sodium_crypto_kx_seed_keypair", sodium),
    ("sodium_crypto_kx_keypair", sodium),
    ("sodium_crypto_kx_client_session_keys", sodium),
    ("sodium_crypto_kx_server_session_keys", sodium),
    ("sodium_crypto_kx_secretkey", sodium),
    ("sodium_crypto_kx_publickey", sodium),
    ("sodium_crypto_pwhash", sodium),
    ("sodium_crypto_pwhash_str", sodium),
    ("sodium_crypto_pwhash_str_needs_rehash", sodium),
    ("sodium_crypto_pwhash_str_verify", sodium),
    ("sodium_crypto_pwhash_scryptsalsa208sha256", sodium),
    ("sodium_crypto_pwhash_scryptsalsa208sha256_str", sodium),
    (
        "sodium_crypto_pwhash_scryptsalsa208sha256_str_verify",
        sodium,
    ),
    ("sodium_crypto_scalarmult", sodium),
    ("sodium_crypto_scalarmult_base", sodium),
    ("sodium_crypto_secretbox", sodium),
    ("sodium_crypto_secretbox_keygen", sodium),
    ("sodium_crypto_secretbox_open", sodium),
    (
        "sodium_crypto_secretstream_xchacha20poly1305_init_push",
        sodium,
    ),
    ("sodium_crypto_secretstream_xchacha20poly1305_push", sodium),
    (
        "sodium_crypto_secretstream_xchacha20poly1305_init_pull",
        sodium,
    ),
    ("sodium_crypto_secretstream_xchacha20poly1305_pull", sodium),
    ("sodium_crypto_secretstream_xchacha20poly1305_rekey", sodium),
    (
        "sodium_crypto_secretstream_xchacha20poly1305_keygen",
        sodium,
    ),
    ("sodium_crypto_shorthash", sodium),
    ("sodium_crypto_shorthash_keygen", sodium),
    ("sodium_crypto_sign", sodium),
    ("sodium_crypto_sign_detached", sodium),
    (
        "sodium_crypto_sign_keypair_from_secretkey_and_publickey",
        sodium,
    ),
    ("sodium_crypto_sign_keypair", sodium),
    ("sodium_crypto_sign_open", sodium),
    ("sodium_crypto_sign_publickey", sodium),
    ("sodium_crypto_sign_publickey_from_secretkey", sodium),
    ("sodium_crypto_sign_secretkey", sodium),
    ("sodium_crypto_sign_seed_keypair", sodium),
    ("sodium_crypto_sign_verify_detached", sodium),
    ("sodium_crypto_sign_ed25519_pk_to_curve25519", sodium),
    ("sodium_crypto_sign_ed25519_sk_to_curve25519", sodium),
    ("sodium_crypto_stream", sodium),
    ("sodium_crypto_stream_keygen", sodium),
    ("sodium_crypto_stream_xor", sodium),
    ("sodium_hex2bin", sodium),
    ("sodium_increment", sodium),
    ("sodium_library_version_major", sodium),
    ("sodium_library_version_minor", sodium),
    ("sodium_version_string", sodium),
    ("sodium_memcmp", sodium),
    ("sodium_memzero", sodium),
    ("sodium_pad", sodium),
    ("sodium_unpad", sodium),
    ("sodium_randombytes_buf", sodium),
    ("sodium_randombytes_uniform", sodium),
    ("sodium_randombytes_random16", sodium),
    ("Sodium\\bin2hex", sodium),
    ("Sodium\\compare", sodium),
    ("Sodium\\crypto_aead_chacha20poly1305_decrypt", sodium),
    ("Sodium\\crypto_aead_chacha20poly1305_encrypt", sodium),
    ("Sodium\\crypto_aead_chacha20poly1305_ietf_decrypt", sodium),
    ("Sodium\\crypto_aead_chacha20poly1305_ietf_encrypt", sodium),
    ("Sodium\\crypto_auth", sodium),
    ("Sodium\\crypto_auth_verify", sodium),
    ("Sodium\\crypto_box", sodium),
    ("Sodium\\crypto_box_keypair", sodium),
    (
        "Sodium\\crypto_box_keypair_from_secretkey_and_publickey",
        sodium,
    ),
    ("Sodium\\crypto_box_open", sodium),
    ("Sodium\\crypto_box_publickey", sodium),
    ("Sodium\\crypto_box_publickey_from_secretkey", sodium),
    ("Sodium\\crypto_box_seal", sodium),
    ("Sodium\\crypto_box_seal_open", sodium),
    ("Sodium\\crypto_box_secretkey", sodium),
    ("Sodium\\crypto_generichash", sodium),
    ("Sodium\\crypto_generichash_final", sodium),
    ("Sodium\\crypto_generichash_init", sodium),
    ("Sodium\\crypto_generichash_update", sodium),
    ("Sodium\\crypto_kx", sodium),
    ("Sodium\\crypto_pwhash", sodium),
    ("Sodium\\crypto_pwhash_str", sodium),
    ("Sodium\\crypto_pwhash_str_verify", sodium),
    ("Sodium\\crypto_pwhash_scryptsalsa208sha256", sodium),
    ("Sodium\\crypto_pwhash_scryptsalsa208sha256_str", sodium),
    (
        "Sodium\\crypto_pwhash_scryptsalsa208sha256_str_verify",
        sodium,
    ),
    ("Sodium\\crypto_scalarmult", sodium),
    ("Sodium\\crypto_scalarmult_base", sodium),
    ("Sodium\\crypto_secretbox", sodium),
    ("Sodium\\crypto_secretbox_open", sodium),
    ("Sodium\\crypto_shorthash", sodium),
    ("Sodium\\crypto_sign", sodium),
    ("Sodium\\crypto_sign_detached", sodium),
    ("Sodium\\crypto_sign_keypair", sodium),
    ("Sodium\\crypto_sign_open", sodium),
    ("Sodium\\crypto_sign_publickey", sodium),
    ("Sodium\\crypto_sign_publickey_from_secretkey", sodium),
    ("Sodium\\crypto_sign_secretkey", sodium),
    ("Sodium\\crypto_sign_seed_keypair", sodium),
    ("Sodium\\crypto_sign_verify_detached", sodium),
    ("Sodium\\crypto_sign_ed25519_pk_to_curve25519", sodium),
    ("Sodium\\crypto_sign_ed25519_sk_to_curve25519", sodium),
    ("Sodium\\crypto_stream", sodium),
    ("Sodium\\crypto_stream_xor", sodium),
    ("Sodium\\hex2bin", sodium),
    ("Sodium\\memcmp", sodium),
    ("Sodium\\memzero", sodium),
    ("Sodium\\randombytes_buf", sodium),
    ("Sodium\\randombytes_uniform", sodium),
    ("Sodium\\randombytes_random16", sodium),
    ("ParagonIE_Sodium_Core32_Int32::__construct", sodium),
    ("ParagonIE_Sodium_Core32_Int32::addInt32", sodium),
    ("ParagonIE_Sodium_Core32_Int32::addInt", sodium),
    ("ParagonIE_Sodium_Core32_Int32::compareInt", sodium),
    ("ParagonIE_Sodium_Core32_Int32::mask", sodium),
    ("ParagonIE_Sodium_Core32_Int32::multiplyLong", sodium),
    ("ParagonIE_Sodium_Core32_Int32::mulIntFast", sodium),
    ("ParagonIE_Sodium_Core32_Int32::mulInt32Fast", sodium),
    ("ParagonIE_Sodium_Core32_Int32::mulInt", sodium),
    ("ParagonIE_Sodium_Core32_Int32::mulInt32", sodium),
    ("ParagonIE_Sodium_Core32_Int32::orInt32", sodium),
    ("ParagonIE_Sodium_Core32_Int32::isGreaterThan", sodium),
    ("ParagonIE_Sodium_Core32_Int32::isLessThanInt", sodium),
    ("ParagonIE_Sodium_Core32_Int32::rotateLeft", sodium),
    ("ParagonIE_Sodium_Core32_Int32::rotateRight", sodium),
    ("ParagonIE_Sodium_Core32_Int32::setUnsignedInt", sodium),
    ("ParagonIE_Sodium_Core32_Int32::shiftLeft", sodium),
    ("ParagonIE_Sodium_Core32_Int32::shiftRight", sodium),
    ("ParagonIE_Sodium_Core32_Int32::subInt", sodium),
    ("ParagonIE_Sodium_Core32_Int32::subInt32", sodium),
    ("ParagonIE_Sodium_Core32_Int32::xorInt32", sodium),
    ("ParagonIE_Sodium_Core32_Int32::fromInt", sodium),
    ("ParagonIE_Sodium_Core32_Int32::fromString", sodium),
    ("ParagonIE_Sodium_Core32_Int32::fromReverseString", sodium),
    ("ParagonIE_Sodium_Core32_Int32::toArray", sodium),
    ("ParagonIE_Sodium_Core32_Int32::toString", sodium),
    ("ParagonIE_Sodium_Core32_Int32::toInt", sodium),
    ("ParagonIE_Sodium_Core32_Int32::toInt32", sodium),
    ("ParagonIE_Sodium_Core32_Int32::toInt64", sodium),
    ("ParagonIE_Sodium_Core32_Int32::toReverseString", sodium),
    ("ParagonIE_Sodium_Core32_Int32::__toString", sodium),
    ("ParagonIE_Sodium_Core32_Int64::__construct", sodium),
    ("ParagonIE_Sodium_Core32_Int64::addInt64", sodium),
    ("ParagonIE_Sodium_Core32_Int64::addInt", sodium),
    ("ParagonIE_Sodium_Core32_Int64::compareInt", sodium),
    ("ParagonIE_Sodium_Core32_Int64::isGreaterThan", sodium),
    ("ParagonIE_Sodium_Core32_Int64::isLessThanInt", sodium),
    ("ParagonIE_Sodium_Core32_Int64::mask64", sodium),
    ("ParagonIE_Sodium_Core32_Int64::mulInt", sodium),
    ("ParagonIE_Sodium_Core32_Int64::ctSelect", sodium),
    ("ParagonIE_Sodium_Core32_Int64::multiplyLong", sodium),
    ("ParagonIE_Sodium_Core32_Int64::mulIntFast", sodium),
    ("ParagonIE_Sodium_Core32_Int64::mulInt64Fast", sodium),
    ("ParagonIE_Sodium_Core32_Int64::mulInt64", sodium),
    ("ParagonIE_Sodium_Core32_Int64::orInt64", sodium),
    ("ParagonIE_Sodium_Core32_Int64::rotateLeft", sodium),
    ("ParagonIE_Sodium_Core32_Int64::rotateRight", sodium),
    ("ParagonIE_Sodium_Core32_Int64::shiftLeft", sodium),
    ("ParagonIE_Sodium_Core32_Int64::shiftRight", sodium),
    ("ParagonIE_Sodium_Core32_Int64::subInt", sodium),
    ("ParagonIE_Sodium_Core32_Int64::subInt64", sodium),
    ("ParagonIE_Sodium_Core32_Int64::xorInt64", sodium),
    ("ParagonIE_Sodium_Core32_Int64::fromInts", sodium),
    ("ParagonIE_Sodium_Core32_Int64::fromInt", sodium),
    ("ParagonIE_Sodium_Core32_Int64::toInt", sodium),
    ("ParagonIE_Sodium_Core32_Int64::fromString", sodium),
    ("ParagonIE_Sodium_Core32_Int64::fromReverseString", sodium),
    ("ParagonIE_Sodium_Core32_Int64::toArray", sodium),
    ("ParagonIE_Sodium_Core32_Int64::toInt32", sodium),
    ("ParagonIE_Sodium_Core32_Int64::toInt64", sodium),
    ("ParagonIE_Sodium_Core32_Int64::setUnsignedInt", sodium),
    ("ParagonIE_Sodium_Core32_Int64::toString", sodium),
    ("ParagonIE_Sodium_Core32_Int64::toReverseString", sodium),
    ("ParagonIE_Sodium_Core32_Int64::__toString", sodium),
    ("ParagonIE_Sodium_Core32_Salsa20::core_salsa20", sodium),
    ("ParagonIE_Sodium_Core32_Salsa20::salsa20", sodium),
    ("ParagonIE_Sodium_Core32_Salsa20::salsa20_xor_ic", sodium),
    ("ParagonIE_Sodium_Core32_Salsa20::salsa20_xor", sodium),
    ("ParagonIE_Sodium_Core32_HSalsa20::hsalsa20", sodium),
    ("ParagonIE_Sodium_Core32_XSalsa20::xsalsa20", sodium),
    ("ParagonIE_Sodium_Core32_XSalsa20::xsalsa20_xor", sodium),
    ("ParagonIE_Sodium_Core32_ChaCha20::stream", sodium),
    ("ParagonIE_Sodium_Core32_ChaCha20::ietfStream", sodium),
    ("ParagonIE_Sodium_Core32_ChaCha20::streamXorIc", sodium),
    ("ParagonIE_Sodium_Core32_ChaCha20::ietfStreamXorIc", sodium),
    ("ParagonIE_Sodium_Core32_HChaCha20::hChaCha20", sodium),
    ("ParagonIE_Sodium_Core32_HChaCha20::hChaCha20Bytes", sodium),
    ("ParagonIE_Sodium_Core32_ChaCha20::quarterRound", sodium),
    ("ParagonIE_Sodium_Core32_ChaCha20::encryptBytes", sodium),
    ("ParagonIE_Sodium_Core32_ChaCha20_Ctx::__construct", sodium),
    ("ParagonIE_Sodium_Core32_ChaCha20_Ctx::offsetExists", sodium),
    ("ParagonIE_Sodium_Core32_ChaCha20_Ctx::offsetGet", sodium),
    ("ParagonIE_Sodium_Core32_ChaCha20_Ctx::offsetSet", sodium),
    ("ParagonIE_Sodium_Core32_ChaCha20_Ctx::offsetUnset", sodium),
    (
        "ParagonIE_Sodium_Core32_ChaCha20_IetfCtx::__construct",
        sodium,
    ),
    ("ParagonIE_Sodium_Core32_XChaCha20::stream", sodium),
    ("ParagonIE_Sodium_Core32_XChaCha20::streamXorIc", sodium),
    ("ParagonIE_Sodium_Core32_XChaCha20::ietfStreamXorIc", sodium),
    ("ParagonIE_Sodium_Core32_SipHash::sipHash24", sodium),
    ("ParagonIE_Sodium_Core32_SipHash::sipRound", sodium),
    ("ParagonIE_Sodium_Core32_Poly1305::onetimeauth", sodium),
    (
        "ParagonIE_Sodium_Core32_Poly1305::onetimeauth_verify",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core32_Poly1305_State::__construct",
        sodium,
    ),
    ("ParagonIE_Sodium_Core32_Poly1305_State::update", sodium),
    ("ParagonIE_Sodium_Core32_Poly1305_State::blocks", sodium),
    ("ParagonIE_Sodium_Core32_Poly1305_State::finish", sodium),
    ("ParagonIE_Sodium_Core32_BLAKE2b::new64", sodium),
    (
        "ParagonIE_Sodium_Crypto32::aead_chacha20poly1305_decrypt",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Crypto32::aead_chacha20poly1305_encrypt",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Crypto32::aead_chacha20poly1305_ietf_decrypt",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Crypto32::aead_chacha20poly1305_ietf_encrypt",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Crypto32::aead_xchacha20poly1305_ietf_decrypt",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Crypto32::aead_xchacha20poly1305_ietf_encrypt",
        sodium,
    ),
    ("ParagonIE_Sodium_Crypto32::auth", sodium),
    ("ParagonIE_Sodium_Crypto32::auth_verify", sodium),
    ("ParagonIE_Sodium_Crypto32::box", sodium),
    ("ParagonIE_Sodium_Crypto32::box_beforenm", sodium),
    ("ParagonIE_Sodium_Crypto32::box_keypair", sodium),
    (
        "ParagonIE_Sodium_Crypto32::box_keypair_from_secretkey_and_publickey",
        sodium,
    ),
    ("ParagonIE_Sodium_Crypto32::box_open", sodium),
    ("ParagonIE_Sodium_Crypto32::box_publickey", sodium),
    (
        "ParagonIE_Sodium_Crypto32::box_publickey_from_secretkey",
        sodium,
    ),
    ("ParagonIE_Sodium_Crypto32::box_seal", sodium),
    ("ParagonIE_Sodium_Crypto32::box_seal_open", sodium),
    ("ParagonIE_Sodium_Crypto32::box_secretkey", sodium),
    ("ParagonIE_Sodium_Crypto32::box_seed_keypair", sodium),
    ("ParagonIE_Sodium_Crypto32::generichash", sodium),
    ("ParagonIE_Sodium_Crypto32::generichash_final", sodium),
    ("ParagonIE_Sodium_Crypto32::generichash_init", sodium),
    (
        "ParagonIE_Sodium_Crypto32::generichash_init_salt_personal",
        sodium,
    ),
    ("ParagonIE_Sodium_Crypto32::generichash_update", sodium),
    ("ParagonIE_Sodium_Crypto32::keyExchange", sodium),
    ("ParagonIE_Sodium_Crypto32::scalarmult", sodium),
    ("ParagonIE_Sodium_Crypto32::scalarmult_base", sodium),
    (
        "ParagonIE_Sodium_Crypto32::scalarmult_throw_if_zero",
        sodium,
    ),
    ("ParagonIE_Sodium_Crypto32::secretbox", sodium),
    ("ParagonIE_Sodium_Crypto32::secretbox_open", sodium),
    (
        "ParagonIE_Sodium_Crypto32::secretbox_xchacha20poly1305",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Crypto32::secretbox_xchacha20poly1305_open",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Crypto32::secretstream_xchacha20poly1305_init_pull",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Crypto32::secretstream_xchacha20poly1305_init_push",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Crypto32::secretstream_xchacha20poly1305_pull",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Crypto32::secretstream_xchacha20poly1305_push",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Crypto32::secretstream_xchacha20poly1305_rekey",
        sodium,
    ),
    ("ParagonIE_Sodium_Crypto32::sign", sodium),
    ("ParagonIE_Sodium_Crypto32::sign_detached", sodium),
    ("ParagonIE_Sodium_Crypto32::sign_open", sodium),
    ("ParagonIE_Sodium_Crypto32::sign_verify_detached", sodium),
    ("sodiumCompatAutoloader", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::cmov", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::equal", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::fe_0", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::fe_1", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::fe_add", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::fe_cmov", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::fe_copy", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::fe_frombytes", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::fe_invert", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::fe_isnegative", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::fe_isnonzero", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::fe_mul", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::fe_neg", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::fe_pow22523", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::fe_sq", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::fe_sq2", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::fe_sub", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::fe_tobytes", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::ge_add", sodium),
    (
        "ParagonIE_Sodium_Core32_Curve25519::ge_double_scalarmult_vartime",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core32_Curve25519::ge_frombytes_negate_vartime",
        sodium,
    ),
    ("ParagonIE_Sodium_Core32_Curve25519::ge_madd", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::ge_msub", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::ge_mul_l", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::ge_p1p1_to_p2", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::ge_p1p1_to_p3", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::ge_p2_0", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::ge_p2_dbl", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::ge_p3_0", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::ge_p3_dbl", sodium),
    (
        "ParagonIE_Sodium_Core32_Curve25519::ge_p3_to_cached",
        sodium,
    ),
    ("ParagonIE_Sodium_Core32_Curve25519::ge_p3_to_p2", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::ge_p3_tobytes", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::ge_precomp_0", sodium),
    (
        "ParagonIE_Sodium_Core32_Curve25519::ge_scalarmult_base",
        sodium,
    ),
    ("ParagonIE_Sodium_Core32_Curve25519::ge_select", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::ge_sub", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::ge_tobytes", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::negative", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::sc_muladd", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::sc_reduce", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519::slide", sodium),
    ("ParagonIE_Sodium_Core32_Ed25519::check_S_lt_L", sodium),
    ("ParagonIE_Sodium_Core32_Ed25519::keypair", sodium),
    ("ParagonIE_Sodium_Core32_Ed25519::pk_to_curve25519", sodium),
    ("ParagonIE_Sodium_Core32_Ed25519::publickey", sodium),
    (
        "ParagonIE_Sodium_Core32_Ed25519::publickey_from_secretkey",
        sodium,
    ),
    ("ParagonIE_Sodium_Core32_Ed25519::secretkey", sodium),
    ("ParagonIE_Sodium_Core32_Ed25519::seed_keypair", sodium),
    ("ParagonIE_Sodium_Core32_Ed25519::sign", sodium),
    ("ParagonIE_Sodium_Core32_Ed25519::sign_detached", sodium),
    ("ParagonIE_Sodium_Core32_Ed25519::sign_open", sodium),
    ("ParagonIE_Sodium_Core32_Ed25519::sk_to_pk", sodium),
    ("ParagonIE_Sodium_Core32_Ed25519::small_order", sodium),
    ("ParagonIE_Sodium_Core32_Ed25519::verify_detached", sodium),
    (
        "ParagonIE_Sodium_Core32_X25519::crypto_scalarmult_curve25519_ref10",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core32_X25519::crypto_scalarmult_curve25519_ref10_base",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core32_X25519::edwards_to_montgomery",
        sodium,
    ),
    ("ParagonIE_Sodium_Core32_X25519::fe_cswap", sodium),
    ("ParagonIE_Sodium_Core32_X25519::fe_mul121666", sodium),
    (
        "ParagonIE_Sodium_Compat::crypto_aead_aes256gcm_is_available",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_aead_aes256gcm_encrypt",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Compat::crypto_aead_aes256gcm_decrypt",
        sodium,
    ),
    ("sodium_crypto_aead_aes256gcm_is_available", sodium),
    ("sodium_crypto_aead_aes256gcm_encrypt", sodium),
    ("sodium_crypto_aead_aes256gcm_decrypt", sodium),
    ("Sodium\\crypto_aead_aes256gcm_is_available", sodium),
    ("Sodium\\crypto_aead_aes256gcm_encrypt", sodium),
    ("Sodium\\crypto_aead_aes256gcm_decrypt", sodium),
    ("ParagonIE_Sodium_Core32_BLAKE2b::to64", sodium),
    ("ParagonIE_Sodium_Core32_BLAKE2b::add64", sodium),
    ("ParagonIE_Sodium_Core32_BLAKE2b::add364", sodium),
    ("ParagonIE_Sodium_Core32_BLAKE2b::xor64", sodium),
    ("ParagonIE_Sodium_Core32_BLAKE2b::rotr64", sodium),
    ("ParagonIE_Sodium_Core32_BLAKE2b::load64", sodium),
    ("ParagonIE_Sodium_Core32_BLAKE2b::store64", sodium),
    ("ParagonIE_Sodium_Core32_BLAKE2b::pseudoConstructor", sodium),
    ("ParagonIE_Sodium_Core32_BLAKE2b::context", sodium),
    ("ParagonIE_Sodium_Core32_BLAKE2b::compress", sodium),
    ("ParagonIE_Sodium_Core32_BLAKE2b::G", sodium),
    ("ParagonIE_Sodium_Core32_BLAKE2b::increment_counter", sodium),
    ("ParagonIE_Sodium_Core32_BLAKE2b::update", sodium),
    ("ParagonIE_Sodium_Core32_BLAKE2b::finish", sodium),
    ("ParagonIE_Sodium_Core32_BLAKE2b::init", sodium),
    (
        "ParagonIE_Sodium_Core32_BLAKE2b::stringToSplFixedArray",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core32_BLAKE2b::SplFixedArrayToString",
        sodium,
    ),
    ("ParagonIE_Sodium_Core32_BLAKE2b::contextToString", sodium),
    ("ParagonIE_Sodium_Core32_BLAKE2b::stringToContext", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519_Fe::fromArray", sodium),
    (
        "ParagonIE_Sodium_Core32_Curve25519_Fe::fromIntArray",
        sodium,
    ),
    ("ParagonIE_Sodium_Core32_Curve25519_Fe::offsetSet", sodium),
    (
        "ParagonIE_Sodium_Core32_Curve25519_Fe::offsetExists",
        sodium,
    ),
    ("ParagonIE_Sodium_Core32_Curve25519_Fe::offsetUnset", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519_Fe::offsetGet", sodium),
    ("ParagonIE_Sodium_Core32_Curve25519_Fe::__debugInfo", sodium),
    (
        "ParagonIE_Sodium_Core32_Curve25519_Ge_Cached::__construct",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core32_Curve25519_Ge_P1p1::__construct",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core32_Curve25519_Ge_P2::__construct",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core32_Curve25519_Ge_P3::__construct",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core32_Curve25519_Ge_Precomp::__construct",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core32_SecretStream_State::__construct",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core32_SecretStream_State::counterReset",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core32_SecretStream_State::fromString",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core32_SecretStream_State::getCombinedNonce",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core32_SecretStream_State::getCounter",
        sodium,
    ),
    ("ParagonIE_Sodium_Core32_SecretStream_State::getKey", sodium),
    (
        "ParagonIE_Sodium_Core32_SecretStream_State::getNonce",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core32_SecretStream_State::incrementCounter",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core32_SecretStream_State::needsRekey",
        sodium,
    ),
    ("ParagonIE_Sodium_Core32_SecretStream_State::rekey", sodium),
    (
        "ParagonIE_Sodium_Core32_SecretStream_State::toString",
        sodium,
    ),
    (
        "ParagonIE_Sodium_Core32_SecretStream_State::xorNonce",
        sodium,
    ),
    ("PHPMailer\\PHPMailer\\SMTP::getDebugLevel", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::setDebugLevel", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::getDebugOutput", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::setDebugOutput", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::getVerp", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::setVerp", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::getSMTPUTF8", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::setSMTPUTF8", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::getTimeout", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::setTimeout", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::getError", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::setError", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::getServerExtList", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::getServerExt", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::getLastReply", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::getLastTransactionID", sodium),
    (
        "PHPMailer\\PHPMailer\\SMTP::recordLastTransactionID",
        sodium,
    ),
    ("PHPMailer\\PHPMailer\\SMTP::parseHelloFields", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::hmac", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::iterateLines", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::errorHandler", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::edebug", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::connect", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::getSMTPConnection", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::startTLS", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::authenticate", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::connected", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::close", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::data", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::hello", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::sendHello", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::mail", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::quit", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::recipient", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::xclient", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::reset", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::sendCommand", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::sendAndMail", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::verify", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::noop", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::turn", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::client_send", sodium),
    ("PHPMailer\\PHPMailer\\SMTP::get_lines", sodium),
    ("PHPMailer\\PHPMailer\\OAuth::__construct", sodium),
    ("PHPMailer\\PHPMailer\\OAuth::getGrant", sodium),
    ("PHPMailer\\PHPMailer\\OAuth::getToken", sodium),
    ("PHPMailer\\PHPMailer\\OAuth::getOauth64", sodium),
    (
        "PHPMailer\\PHPMailer\\OAuthTokenProvider::getOauth64",
        sodium,
    ),
    ("PHPMailer\\PHPMailer\\POP3::popBeforeSmtp", sodium),
    ("PHPMailer\\PHPMailer\\POP3::authorise", sodium),
    ("PHPMailer\\PHPMailer\\POP3::connect", sodium),
    ("PHPMailer\\PHPMailer\\POP3::login", sodium),
    ("PHPMailer\\PHPMailer\\POP3::disconnect", sodium),
    ("PHPMailer\\PHPMailer\\POP3::getResponse", sodium),
    ("PHPMailer\\PHPMailer\\POP3::sendString", sodium),
    ("PHPMailer\\PHPMailer\\PHPMailer::DKIM_Add", sodium),
    ("PHPMailer\\PHPMailer\\PHPMailer::DKIM_Sign", sodium),
    ("PHPMailer\\PHPMailer\\PHPMailer::__destruct", sodium),
    ("PHPMailer\\PHPMailer\\PHPMailer::getSMTPInstance", sodium),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::getSmtpErrorMessage",
        sodium,
    ),
    ("PHPMailer\\PHPMailer\\PHPMailer::mailPassthru", sodium),
    ("PHPMailer\\PHPMailer\\PHPMailer::mailSend", sodium),
    ("PHPMailer\\PHPMailer\\PHPMailer::postSend", sodium),
    ("PHPMailer\\PHPMailer\\PHPMailer::preSend", sodium),
    ("PHPMailer\\PHPMailer\\PHPMailer::send", sodium),
    ("PHPMailer\\PHPMailer\\PHPMailer::sendmailSend", sodium),
    ("PHPMailer\\PHPMailer\\PHPMailer::setOAuth", sodium),
    ("PHPMailer\\PHPMailer\\PHPMailer::setSMTPInstance", sodium),
    ("PHPMailer\\PHPMailer\\PHPMailer::smtpClose", sodium),
    ("PHPMailer\\PHPMailer\\PHPMailer::smtpConnect", sodium),
    ("PHPMailer\\PHPMailer\\PHPMailer::smtpSend", sodium),
    ("getid3_lib::XML2array", sodium),
    ("getid3_lib::SimpleXMLelement2array", sodium),
    ("getid3_lib::hash_data", sodium),
    ("getid3_lib::CopyFileParts", sodium),
    ("getid3_lib::iconv_fallback", sodium),
    ("getid3_lib::GetDataImageSize", sodium),
    ("getid3_lib::CopyTagsToComments", sodium),
    ("getid3_lib::IncludeDependency", sodium),
    ("getid3_lib::getFileSizeSyscall", sodium),
    ("getid3_lib::truepath", sodium),
    ("getid3_handler::__construct", sodium),
    ("getid3_handler::Analyze", sodium),
    ("getid3_handler::AnalyzeString", sodium),
    ("getid3_handler::setStringMode", sodium),
    ("getid3_handler::ftell", sodium),
    ("getid3_handler::fread", sodium),
    ("getid3_handler::fseek", sodium),
    ("getid3_handler::fgets", sodium),
    ("getid3_handler::feof", sodium),
    ("getid3_handler::isDependencyFor", sodium),
    ("getid3_handler::error", sodium),
    ("getid3_handler::warning", sodium),
    ("getid3_handler::notice", sodium),
    ("getid3_handler::saveAttachment", sodium),
    ("sodium_crypto_core_ristretto255_add", sodium),
    ("sodium_crypto_core_ristretto255_from_hash", sodium),
    ("sodium_crypto_core_ristretto255_is_valid_point", sodium),
    ("sodium_crypto_core_ristretto255_random", sodium),
    ("sodium_crypto_core_ristretto255_scalar_add", sodium),
    ("sodium_crypto_core_ristretto255_scalar_complement", sodium),
    ("sodium_crypto_core_ristretto255_scalar_invert", sodium),
    ("sodium_crypto_core_ristretto255_scalar_mul", sodium),
    ("sodium_crypto_core_ristretto255_scalar_negate", sodium),
    ("sodium_crypto_core_ristretto255_scalar_random", sodium),
    ("sodium_crypto_core_ristretto255_scalar_reduce", sodium),
    ("sodium_crypto_core_ristretto255_scalar_sub", sodium),
    ("sodium_crypto_core_ristretto255_sub", sodium),
    ("sodium_crypto_scalarmult_ristretto255", sodium),
    ("sodium_crypto_scalarmult_ristretto255_base", sodium),
    ("sodium_crypto_stream_xchacha20", sodium),
    ("sodium_crypto_stream_xchacha20_keygen", sodium),
    ("sodium_crypto_stream_xchacha20_xor", sodium),
    ("sodium_crypto_stream_xchacha20_xor_ic", sodium),
    ("sodium_crypto_aead_aegis128l_decrypt", sodium),
    ("sodium_crypto_aead_aegis128l_encrypt", sodium),
    ("sodium_crypto_aead_aegis256_decrypt", sodium),
    ("sodium_crypto_aead_aegis256_encrypt", sodium),
    ("ParagonIE_Sodium_Core_AES::sbox", sodium),
    ("ParagonIE_Sodium_Core_AES::invSbox", sodium),
    ("ParagonIE_Sodium_Core_AES::processInversion", sodium),
    ("ParagonIE_Sodium_Core_AES::subWord", sodium),
    ("ParagonIE_Sodium_Core_AES::keySchedule", sodium),
    ("ParagonIE_Sodium_Core_AES::addRoundKey", sodium),
    ("ParagonIE_Sodium_Core_AES::decryptBlockECB", sodium),
    ("ParagonIE_Sodium_Core_AES::encryptBlockECB", sodium),
    ("ParagonIE_Sodium_Core_AES::bitsliceEncryptBlock", sodium),
    ("ParagonIE_Sodium_Core_AES::aesRound", sodium),
    ("ParagonIE_Sodium_Core_AES::doubleRound", sodium),
    ("ParagonIE_Sodium_Core_AES::bitsliceDecryptBlock", sodium),
    // wp-includes/deprecated.php
    ("get_settings", deprecated),
    ("noindex", deprecated),
    ("wp_no_robots", deprecated),
    ("make_url_footnote", deprecated),
    ("wp_convert_bytes_to_hr", deprecated),
    ("wp_htmledit_pre", deprecated),
    ("wp_richedit_pre", deprecated),
    ("wp_tinycolor_bound01", deprecated),
    ("_wp_tinycolor_bound_alpha", deprecated),
    ("wp_tinycolor_rgb_to_rgb", deprecated),
    ("wp_tinycolor_hue_to_rgb", deprecated),
    ("wp_tinycolor_hsl_to_rgb", deprecated),
    ("wp_tinycolor_string_to_rgb", deprecated),
    ("wp_timezone_supported", deprecated),
    ("gzip_compression", deprecated),
    ("global_terms_enabled", deprecated),
    ("is_comments_popup", deprecated),
    ("is_plugin_page", deprecated),
    ("debug_fopen", deprecated),
    ("debug_fclose", deprecated),
    ("debug_fwrite", deprecated),
    ("default_topic_count_text", deprecated),
    ("popuplinks", deprecated),
    ("wp_skip_border_serialization", deprecated),
    ("wp_skip_spacing_serialization", deprecated),
    ("wp_skip_dimensions_serialization", deprecated),
    ("addslashes_gpc", deprecated),
    ("attribute_escape", deprecated),
    ("js_escape", deprecated),
    ("clean_url", deprecated),
    ("wp_specialchars", deprecated),
    ("like_escape", deprecated),
    ("format_to_post", deprecated),
    ("wp_kses_js_entities", deprecated),
    ("clean_pre", deprecated),
    ("funky_javascript_fix", deprecated),
    ("funky_javascript_callback", deprecated),
    ("addslashes_strings_only", deprecated),
    ("wp_slash_strings_only", deprecated),
    // Theme JSON and global styles.
    ("theme-css-front", theme_css_front),
    ("theme-css-styles", theme_css_styles),
    ("theme-css-body", |_, input| {
        Ok(json!(wprs_theme::stylesheet::body(&merged_theme(input)?)?))
    }),
    ("theme-css-root-layout", |_, input| {
        Ok(json!(wprs_theme::stylesheet::root_layout(&merged_theme(
            input
        )?)?))
    }),
    ("theme-css-presets", |_, input| {
        Ok(json!(wprs_theme::stylesheet::presets(&merged_theme(
            input
        )?)?))
    }),
    ("theme-css-variables", |_, input| {
        Ok(json!(wprs_theme::stylesheet::variables(&merged_theme(
            input
        )?)?))
    }),
    ("theme-json", |_, input| {
        Ok(wprs_theme::theme_json::resolve(input)?)
    }),
    ("theme-json-constants", |_, _| {
        Ok(wprs_theme::theme_json::constants().clone())
    }),
    (
        "theme-remove-insecure-properties",
        theme_remove_insecure_properties,
    ),
    ("theme-global-helpers", theme_global_helpers),
    ("theme-style-engine", theme_style_engine),
    ("theme-json-resolver", theme_json_resolver),
    ("theme-json-methods", theme_json_methods),
    ("duotone-methods", duotone_methods),
    ("block-template-api", block_template_api),
    ("theme-pattern", theme_pattern),
    // HTML API and blocks.
    ("WP_HTML_Decoder::decode", |_, input| {
        Ok(crate::html_vectors::replay(input)?)
    }),
    ("WP_HTML_Tag_Processor::next_token", |_, input| {
        Ok(crate::tag_vectors::replay(input)?)
    }),
    ("WP_HTML_Processor::next_token", |_, input| {
        Ok(crate::html_processor_vectors::replay(
            "WP_HTML_Processor::next_token",
            input,
        )?)
    }),
    ("WP_HTML_Tag_Processor::set_modifiable_text", |_, input| {
        Ok(crate::html_processor_vectors::replay(
            "WP_HTML_Tag_Processor::set_modifiable_text",
            input,
        )?)
    }),
    ("WP_HTML_Doctype_Info::from_doctype_token", |_, input| {
        Ok(crate::html_processor_vectors::replay(
            "WP_HTML_Doctype_Info::from_doctype_token",
            input,
        )?)
    }),
    ("WP_HTML_Processor::is_special", |_, input| {
        Ok(crate::html_processor_vectors::replay(
            "WP_HTML_Processor::is_special",
            input,
        )?)
    }),
    ("remove_block_asset_path_prefix", |_, input| {
        Ok(crate::blocks_pure_vectors::replay(
            "remove_block_asset_path_prefix",
            input,
        )?)
    }),
    ("generate_block_asset_handle", |_, input| {
        Ok(crate::blocks_pure_vectors::replay(
            "generate_block_asset_handle",
            input,
        )?)
    }),
    ("get_comment_delimited_block_content", |_, input| {
        Ok(crate::blocks_pure_vectors::replay(
            "get_comment_delimited_block_content",
            input,
        )?)
    }),
    ("has_block", |_, input| {
        Ok(crate::blocks_pure_vectors::replay("has_block", input)?)
    }),
    ("remove_serialized_parent_block", |_, input| {
        Ok(crate::blocks_pure_vectors::replay(
            "remove_serialized_parent_block",
            input,
        )?)
    }),
    ("extract_serialized_parent_block", |_, input| {
        Ok(crate::blocks_pure_vectors::replay(
            "extract_serialized_parent_block",
            input,
        )?)
    }),
    ("wp_migrate_old_typography_shape", |_, input| {
        Ok(crate::blocks_pure_vectors::replay(
            "wp_migrate_old_typography_shape",
            input,
        )?)
    }),
    ("get_block_metadata_i18n_schema", |_, input| {
        Ok(crate::blocks_pure_vectors::replay(
            "get_block_metadata_i18n_schema",
            input,
        )?)
    }),
    ("traverse_and_serialize_block", |_, input| {
        Ok(crate::blocks_pure_vectors::replay(
            "traverse_and_serialize_block",
            input,
        )?)
    }),
    ("traverse_and_serialize_blocks", |_, input| {
        Ok(crate::blocks_pure_vectors::replay(
            "traverse_and_serialize_blocks",
            input,
        )?)
    }),
    ("apply_block_hooks_to_content", |_, input| {
        Ok(crate::blocks_pure_vectors::replay(
            "apply_block_hooks_to_content",
            input,
        )?)
    }),
    ("insert_hooked_blocks", |_, input| {
        Ok(crate::blocks_pure_vectors::replay(
            "insert_hooked_blocks",
            input,
        )?)
    }),
    ("set_ignored_hooked_blocks_metadata", |_, input| {
        Ok(crate::blocks_pure_vectors::replay(
            "set_ignored_hooked_blocks_metadata",
            input,
        )?)
    }),
    ("get_dynamic_block_names", |_, input| {
        Ok(crate::blocks_pure_vectors::replay(
            "get_dynamic_block_names",
            input,
        )?)
    }),
    ("get_hooked_blocks", |_, input| {
        Ok(crate::blocks_pure_vectors::replay(
            "get_hooked_blocks",
            input,
        )?)
    }),
    (
        "_wp_customize_changeset_filter_insert_post_data",
        |_, input| {
            Ok(crate::theme_pure_vectors::replay(
                "_wp_customize_changeset_filter_insert_post_data",
                input,
            )?)
        },
    ),
    ("WP_Block_Processor::next_token", |_, input| {
        Ok(crate::block_processor_vectors::replay(
            "WP_Block_Processor::next_token",
            input,
        )?)
    }),
    (
        "WP_Block_Processor::allocate_and_return_parsed_attributes",
        |_, input| {
            Ok(crate::block_processor_vectors::replay(
                "WP_Block_Processor::allocate_and_return_parsed_attributes",
                input,
            )?)
        },
    ),
    ("WP_Block_Processor::are_equal_block_types", |_, input| {
        Ok(crate::block_processor_vectors::replay(
            "WP_Block_Processor::are_equal_block_types",
            input,
        )?)
    }),
    ("WP_Block_Processor::normalize_block_type", |_, input| {
        Ok(crate::block_processor_vectors::replay(
            "WP_Block_Processor::normalize_block_type",
            input,
        )?)
    }),
    ("wpdb::prepare", |_, input| {
        Ok(crate::wpdb_vectors::replay("wpdb::prepare", input)?)
    }),
    ("wpdb::esc_like", |_, input| {
        Ok(crate::wpdb_vectors::replay("wpdb::esc_like", input)?)
    }),
    ("wpdb::_real_escape", |_, input| {
        Ok(crate::wpdb_vectors::replay("wpdb::_real_escape", input)?)
    }),
    ("wpdb::_escape", |_, input| {
        Ok(crate::wpdb_vectors::replay("wpdb::_escape", input)?)
    }),
    ("wpdb::escape", |_, input| {
        Ok(crate::wpdb_vectors::replay("wpdb::escape", input)?)
    }),
    ("wpdb::_weak_escape", |_, input| {
        Ok(crate::wpdb_vectors::replay("wpdb::_weak_escape", input)?)
    }),
    ("wpdb::escape_by_ref", |_, input| {
        Ok(crate::wpdb_vectors::replay("wpdb::escape_by_ref", input)?)
    }),
    ("wpdb::quote_identifier", |_, input| {
        Ok(crate::wpdb_vectors::replay(
            "wpdb::quote_identifier",
            input,
        )?)
    }),
    ("wpdb::get_table_from_query", |_, input| {
        Ok(crate::wpdb_vectors::replay(
            "wpdb::get_table_from_query",
            input,
        )?)
    }),
    ("wpdb::check_ascii", |_, input| {
        Ok(crate::wpdb_vectors::replay("wpdb::check_ascii", input)?)
    }),
    ("wp_fix_server_vars", |_, input| {
        Ok(crate::load_env_vectors::replay(
            "wp_fix_server_vars",
            input,
        )?)
    }),
    (
        "wp_populate_basic_auth_from_authorization_header",
        |_, input| {
            Ok(crate::load_env_vectors::replay(
                "wp_populate_basic_auth_from_authorization_header",
                input,
            )?)
        },
    ),
    ("is_ssl", |_, input| {
        Ok(crate::load_env_vectors::replay("is_ssl", input)?)
    }),
    ("wp_is_json_request", |_, input| {
        Ok(crate::load_env_vectors::replay(
            "wp_is_json_request",
            input,
        )?)
    }),
    ("wp_is_jsonp_request", |_, input| {
        Ok(crate::load_env_vectors::replay(
            "wp_is_jsonp_request",
            input,
        )?)
    }),
    ("wp_is_json_media_type", |_, input| {
        Ok(crate::load_env_vectors::replay(
            "wp_is_json_media_type",
            input,
        )?)
    }),
    ("wp_is_xml_request", |_, input| {
        Ok(crate::load_env_vectors::replay("wp_is_xml_request", input)?)
    }),
    ("wp_js_dataset_name", |_, input| {
        Ok(crate::scripts_pure_vectors::replay(
            "wp_js_dataset_name",
            input,
        )?)
    }),
    ("wp_html_custom_data_attribute_name", |_, input| {
        Ok(crate::scripts_pure_vectors::replay(
            "wp_html_custom_data_attribute_name",
            input,
        )?)
    }),
    ("wp_prototype_before_jquery", |_, input| {
        Ok(crate::scripts_pure_vectors::replay(
            "wp_prototype_before_jquery",
            input,
        )?)
    }),
    ("_wp_normalize_relative_css_links", |_, input| {
        Ok(crate::scripts_pure_vectors::replay(
            "_wp_normalize_relative_css_links",
            input,
        )?)
    }),
    ("wp_scripts_get_suffix", |_, input| {
        Ok(crate::scripts_pure_vectors::replay(
            "wp_scripts_get_suffix",
            input,
        )?)
    }),
    ("wp_should_load_separate_core_block_assets", |_, input| {
        Ok(crate::scripts_pure_vectors::replay(
            "wp_should_load_separate_core_block_assets",
            input,
        )?)
    }),
    ("wp_should_load_block_assets_on_demand", |_, input| {
        Ok(crate::scripts_pure_vectors::replay(
            "wp_should_load_block_assets_on_demand",
            input,
        )?)
    }),
    ("_wp_filter_post_meta_footnotes", |_, input| {
        Ok(crate::blocks_pure_vectors::replay(
            "_wp_filter_post_meta_footnotes",
            input,
        )?)
    }),
    ("_wp_footnotes_kses_init", |_, input| {
        Ok(crate::blocks_pure_vectors::replay(
            "_wp_footnotes_kses_init",
            input,
        )?)
    }),
    ("do_blocks", |_, input| {
        Ok(crate::render_vectors::replay(input)?)
    }),
    ("filter_block_content", |_, input| {
        Ok(crate::block_vectors::replay_filter(input)?)
    }),
    ("parse_blocks", |_, input| {
        Ok(crate::block_vectors::replay(input)?)
    }),
    // Formatting.
    ("wptexturize", texturize),
    ("wpautop", texturize),
    ("shortcode_unautop", texturize),
    ("capital_P_dangit", texturize),
    ("ent2ncr", texturize),
    ("convert_chars", texturize),
    ("wp_trim_words", texturize),
    ("convert_smilies", texturize),
    // formatting.php string helpers.
    ("trailingslashit", strings),
    ("untrailingslashit", strings),
    ("backslashit", strings),
    ("zeroise", strings),
    ("sanitize_hex_color", strings),
    ("sanitize_hex_color_no_hash", strings),
    ("maybe_hash_hex_color", strings),
    ("tag_escape", strings),
    ("sanitize_mime_type", strings),
    ("sanitize_locale_name", strings),
    ("seems_utf8", strings),
    ("wp_basename", strings),
    ("url_shorten", strings),
    ("convert_invalid_entities", strings),
    ("remove_accents", strings),
    ("utf8_uri_encode", strings),
    ("_split_str_by_whitespace", strings),
    ("normalize_whitespace", strings),
    ("wp_make_link_relative", strings),
    ("sanitize_sql_orderby", strings),
    ("wp_html_excerpt", strings),
    ("sanitize_key", strings),
    ("links_add_target", url),
    ("htmlentities2", url),
    ("esc_textarea", url),
    ("esc_xml", url),
    ("esc_js", url),
    ("wp_specialchars_decode", url),
    ("wp_slash", url),
    ("wp_unslash", url),
    ("stripslashes_deep", url),
    ("stripslashes_from_strings_only", url),
    ("urlencode_deep", url),
    ("rawurlencode_deep", url),
    ("urldecode_deep", url),
    ("map_deep", url),
    ("WP_Http::make_absolute_url", url),
    ("links_add_base_url", url),
    ("_links_add_base", url),
    ("wp_parse_str", url),
    ("sanitize_title_for_query", url),
    ("balanceTags", url),
    ("human_time_diff", url),
    ("wp_targeted_link_rel_callback", url),
    ("wp_targeted_link_rel", url),
    ("sanitize_trackback_urls", url),
    ("iso8601_timezone_to_offset", url),
    ("iso8601_to_datetime", url),
    ("format_to_edit", url),
    ("format_for_editor", url),
    ("wp_pre_kses_less_than_callback", url),
    ("_wp_iso_convert", url),
    ("wp_iso_descrambler", url),
    ("_wp_emoji_list", url),
    ("wp_encode_emoji", url),
    ("wp_staticize_emoji", url),
    ("wp_staticize_emoji_for_email", url),
    ("get_gmt_from_date", url),
    ("get_date_from_gmt", url),
    ("wp_sprintf", url),
    ("wp_sprintf_l", url),
    ("sanitize_file_name", url),
    ("esc_sql", url),
    ("wp_init_targeted_link_rel_filters", url),
    ("wp_remove_targeted_link_rel_filters", url),
    ("wp_pre_kses_block_attributes", url),
    ("wp_kses_version", url),
    ("wp_kses_stripslashes", url),
    ("wp_kses_html_error", url),
    ("wp_kses_array_lc", url),
    ("_wp_add_global_attributes", url),
    ("_wp_kses_decode_entities_chr", url),
    ("_wp_kses_decode_entities_chr_hexdec", url),
    ("wp_kses_named_entities", url),
    ("wp_kses_xml_named_entities", url),
    ("wp_kses_normalize_entities2", url),
    ("wp_kses_normalize_entities3", url),
    ("_wp_kses_allow_note_mention_span", url),
    ("_wp_kses_sanitize_note_mention_classes", url),
    ("_wp_kses_restricts_attribute_values", url),
    ("_wp_kses_directive_binds_value_restricted_attribute", url),
    ("_wp_kses_allow_pdf_objects", url),
    ("wp_kses_check_attr_val", url),
    ("safecss_filter_attr", url),
    ("wp_kses_allowed_html", url),
    ("wp_kses_hook", url),
    ("wp_kses_attr_check", url),
    ("wp_kses_attr", url),
    ("wp_kses_split2", url),
    ("_wp_kses_split_callback", url),
    ("wp_kses_split", url),
    ("wp_kses", url),
    ("wp_kses_post", url),
    ("wp_kses_post_deep", url),
    ("wp_filter_kses", url),
    ("wp_filter_post_kses", url),
    ("wp_filter_nohtml_kses", url),
    ("kses_init_filters", url),
    ("kses_remove_filters", url),
    ("kses_init", url),
    ("wp_rel_callback", url),
    ("wp_rel_nofollow_callback", url),
    ("wp_rel_nofollow", url),
    ("wp_rel_ugc", url),
    ("get_url_in_content", url),
    ("antispambot", url),
    // Context-free functions.php helpers.
    ("is_serialized", functions_php),
    ("is_serialized_string", functions_php),
    ("bool_from_yn", functions_php),
    ("wp_is_stream", functions_php),
    ("wp_normalize_path", functions_php),
    ("path_is_absolute", functions_php),
    ("path_join", functions_php),
    ("validate_file", functions_php),
    ("wp_is_uuid", functions_php),
    ("get_status_header_desc", functions_php),
    ("wp_get_mime_types", functions_php),
    ("wp_get_ext_types", functions_php),
    ("wp_check_filetype", functions_php),
    ("wp_ext2type", functions_php),
    ("wp_get_default_extension_for_mime_type", functions_php),
    ("wp_is_heic_image_mime_type", functions_php),
    ("wp_fuzzy_number_match", functions_php),
    ("human_readable_duration", functions_php),
    ("wp_parse_list", functions_php),
    ("_wp_to_kebab_case", functions_php),
    ("number_format_i18n", functions_php),
    ("size_format", functions_php),
    ("wp_parse_id_list", functions_php),
    ("wp_is_numeric_array", functions_php),
    ("wp_array_slice_assoc", functions_php),
    ("_wp_array_get", functions_php),
    ("_wp_array_set", functions_php),
    ("wp_checkdate", functions_php),
    ("wp_list_pluck", functions_php),
    ("maybe_serialize", functions_php),
    ("maybe_unserialize", functions_php),
    ("wp_filter_object_list", functions_php),
    ("wp_list_filter", functions_php),
    ("__return_true", functions_php),
    ("__return_false", functions_php),
    ("__return_zero", functions_php),
    ("__return_empty_array", functions_php),
    ("__return_null", functions_php),
    ("__return_empty_string", functions_php),
    ("_cleanup_header_comment", functions_php),
    ("_wp_mysql_week", functions_php),
    ("get_tag_regex", functions_php),
    ("wp_unique_id", functions_php),
    ("wp_unique_prefixed_id", functions_php),
    ("wp_unique_id_from_values", functions_php),
    ("_deprecated_function", functions_php),
    ("_deprecated_constructor", functions_php),
    ("_deprecated_class", functions_php),
    ("_deprecated_file", functions_php),
    ("_deprecated_argument", functions_php),
    ("_deprecated_hook", functions_php),
    ("_doing_it_wrong", functions_php),
    ("wp_has_noncharacters", functions_php),
    ("_wp_has_noncharacters_fallback", functions_php),
    ("_wp_scan_utf8", functions_php),
    ("_wp_is_valid_utf8_fallback", functions_php),
    ("_wp_scrub_utf8_fallback", functions_php),
    ("_wp_utf8_codepoint_count", functions_php),
    ("_wp_utf8_codepoint_span", functions_php),
    ("_wp_utf8_encode_fallback", functions_php),
    ("_wp_utf8_decode_fallback", functions_php),
    ("_wp_filter_build_unique_id", functions_php),
    ("plugin_basename", functions_php),
    ("wp_register_plugin_realpath", functions_php),
    ("plugin_dir_path", functions_php),
    ("plugin_dir_url", functions_php),
    ("plugins_url", functions_php),
    ("register_activation_hook", functions_php),
    ("register_deactivation_hook", functions_php),
    ("register_uninstall_hook", functions_php),
    ("add_action", functions_php),
    ("remove_action", functions_php),
    ("remove_all_actions", functions_php),
    ("has_action", functions_php),
    ("current_action", functions_php),
    ("doing_action", functions_php),
    ("apply_filters_ref_array", functions_php),
    ("do_action_ref_array", functions_php),
    ("_wp_call_all_hook", functions_php),
    ("apply_filters_deprecated", functions_php),
    ("do_action_deprecated", functions_php),
    ("_wp_json_convert_string", functions_php),
    ("_wp_json_sanity_check", functions_php),
    ("_http_build_query", functions_php),
    ("remove_query_arg", functions_php),
    ("wp_removable_query_args", functions_php),
    ("add_magic_quotes", functions_php),
    ("wp_parse_args", functions_php),
    ("wp_recursive_ksort", functions_php),
    ("wp_list_sort", functions_php),
    ("wp_extract_urls", functions_php),
    ("_wp_json_prepare_data", functions_php),
    ("wp_check_jsonp_callback", functions_php),
    ("wp_json_encode", functions_php),
    ("force_ssl_admin", functions_php),
    ("wp_suspend_cache_invalidation", functions_php),
    ("_wp_timezone_choice_usort_callback", functions_php),
    ("wp_find_hierarchy_loop_tortoise_hare", functions_php),
    ("wp_find_hierarchy_loop", functions_php),
    ("_validate_cache_id", functions_php),
    ("xmlrpc_getposttitle", functions_php),
    ("xmlrpc_getpostcategory", functions_php),
    ("xmlrpc_removepostdata", functions_php),
    ("wp_get_wp_version", functions_php),
    ("is_wp_version_compatible", functions_php),
    ("is_php_version_compatible", functions_php),
    ("wp_get_default_update_php_url", functions_php),
    ("wp_get_default_update_https_url", functions_php),
    ("wp_get_update_php_url", functions_php),
    ("wp_get_update_https_url", functions_php),
    ("wp_get_direct_php_update_url", functions_php),
    ("wp_get_direct_update_https_url", functions_php),
    ("wp_get_update_php_annotation", functions_php),
    ("wp_update_php_annotation", functions_php),
    ("wp_direct_php_update_button", functions_php),
    ("wp_get_admin_notice", functions_php),
    ("wp_admin_notice", functions_php),
    ("wp_fast_hash", functions_php),
    ("wp_verify_fast_hash", functions_php),
    ("wp_timezone_string", functions_php),
    ("get_weekstartend", functions_php),
    ("wp_maybe_decline_date", functions_php),
    ("wp_date", functions_php),
    ("date_i18n", functions_php),
    ("mysql2date", functions_php),
    ("current_time", functions_php),
    ("is_new_day", functions_php),
    ("wp_get_raw_referer", functions_php),
    ("wp_referer_field", functions_php),
    ("wp_nonce_url", functions_php),
    ("wp_nonce_field", functions_php),
    ("mbstring_binary_safe_encoding", functions_php),
    ("reset_mbstring_encoding", functions_php),
    ("is_lighttpd_before_150", functions_php),
    ("apache_mod_loaded", functions_php),
    ("iis7_supports_permalinks", functions_php),
    ("_mce_set_direction", functions_php),
    ("_config_wp_home", functions_php),
    ("_config_wp_siteurl", functions_php),
    ("wp_is_serving_rest_request", functions_php),
    ("_device_can_upload", functions_php),
    ("wp_post_preview_js", functions_php),
    ("wp_generate_uuid4", functions_php),
    ("_wp_check_existing_file_names", functions_php),
    ("_wp_check_alternate_file_names", functions_php),
    ("wp_mkdir_p", functions_php),
    ("wp_is_writable", functions_php),
    ("win_is_writable", functions_php),
    ("wp_filesize", functions_php),
    ("wp_delete_file", functions_php),
    ("wp_delete_file_from_directory", functions_php),
    ("get_allowed_mime_types", functions_php),
    ("get_file_data", functions_php),
    ("wp_trigger_error", functions_php),
    ("wp_json_file_decode", functions_php),
    ("_get_non_cached_ids", functions_php),
    ("wp_cache_set_last_changed", functions_php),
    ("wp_cache_get_last_changed", functions_php),
    ("wp_timezone", functions_php),
    ("current_datetime", functions_php),
    ("wp_get_referer", functions_php),
    ("wp_get_original_referer", functions_php),
    ("wp_original_referer_field", functions_php),
    ("_wp_die_process_input", functions_php),
    ("_json_wp_die_handler", functions_php),
    ("_jsonp_wp_die_handler", functions_php),
    ("_xml_wp_die_handler", functions_php),
    ("_xmlrpc_wp_die_handler", functions_php),
    ("_scalar_wp_die_handler", functions_php),
    ("wp_send_json", functions_php),
    ("wp_send_json_success", functions_php),
    ("wp_send_json_error", functions_php),
    ("get_temp_dir", functions_php),
    ("_wp_upload_dir", functions_php),
    ("wp_upload_dir", functions_php),
    ("wp_get_upload_dir", functions_php),
    ("wp_unique_filename", functions_php),
    ("wp_upload_bits", functions_php),
    ("recurse_dirsize", functions_php),
    ("wp_guess_url", functions_php),
    ("is_main_site", functions_php),
    ("get_main_site_id", functions_php),
    ("is_main_network", functions_php),
    ("get_main_network_id", functions_php),
    ("is_site_meta_supported", functions_php),
    ("wp_auth_check", functions_php),
    ("get_num_queries", functions_php),
    ("wp_get_server_protocol", functions_php),
    ("wp_convert_hr_to_bytes", functions_php),
    ("wp_is_ini_value_changeable", functions_php),
    ("status_header", functions_php),
    ("wp_get_nocache_headers", functions_php),
    ("get_dirsize", functions_php),
    ("clean_dirsize_cache", functions_php),
    ("wp_raise_memory_limit", functions_php),
    ("wp_debug_backtrace_summary", functions_php),
    ("wp_auth_check_load", functions_php),
    ("wp_auth_check_html", functions_php),
    ("wp_maybe_load_widgets", functions_php),
    ("wp_widgets_add_menu", functions_php),
    ("wp_schedule_delete_old_privacy_export_files", functions_php),
    ("wp_schedule_personal_data_cleanup_requests", functions_php),
    ("_delete_option_fresh_site", option_api),
    ("is_blog_installed", option_api),
    // shortcodes.php pure helpers.
    ("get_shortcode_regex", shortcodes),
    ("get_shortcode_atts_regex", shortcodes),
    ("shortcode_parse_atts", shortcodes),
    ("unescape_invalid_shortcodes", shortcodes),
    ("get_shortcode_tags_in_content", shortcodes),
    ("has_shortcode", shortcodes),
    ("strip_shortcodes", shortcodes),
    ("do_shortcodes_in_html_tags", shortcodes),
    ("do_shortcode", shortcodes),
    ("add_shortcode", shortcodes),
    ("remove_shortcode", shortcodes),
    ("remove_all_shortcodes", shortcodes),
    ("shortcode_exists", shortcodes),
    ("shortcode_atts", shortcodes),
    ("_filter_do_shortcode_context", shortcodes),
    ("apply_shortcodes", shortcodes),
    ("do_shortcode_tag", shortcodes),
    // Hooks, cache, options and transients.
    ("hooks", |_, input| Ok(crate::hook_vectors::replay(input)?)),
    ("cache", |_, input| Ok(crate::cache_vectors::replay(input)?)),
    ("options", |_, input| {
        Ok(crate::option_vectors::replay(input)?)
    }),
    ("wp_protect_special_option", option_api),
    ("form_option", option_api),
    ("register_setting", option_api),
    ("unregister_setting", option_api),
    ("get_registered_settings", option_api),
    ("filter_default_option", option_api),
    ("register_initial_settings", option_api),
    ("wp_prime_option_caches_by_group", option_api),
    ("get_network_option", option_api),
    ("add_network_option", option_api),
    ("update_network_option", option_api),
    ("delete_network_option", option_api),
    ("wp_prime_network_option_caches", option_api),
    ("wp_load_core_site_options", option_api),
    ("wp_user_settings", option_api),
    ("get_user_setting", option_api),
    ("set_user_setting", option_api),
    ("delete_user_setting", option_api),
    ("get_all_user_settings", option_api),
    ("wp_set_all_user_settings", option_api),
    ("delete_all_user_settings", option_api),
    // Core Metadata API (wp-includes/meta.php & class-wp-metadata-lazyloader.php).
    ("_get_meta_table", meta_api),
    ("_wp_register_meta_args_allowed_list", meta_api),
    ("sanitize_meta", meta_api),
    ("register_meta", meta_api),
    ("unregister_meta_key", meta_api),
    ("get_registered_meta_keys", meta_api),
    ("registered_meta_key_exists", meta_api),
    ("filter_default_metadata", meta_api),
    ("get_metadata_default", meta_api),
    ("get_metadata_raw", meta_api),
    ("get_metadata", meta_api),
    ("get_registered_metadata", meta_api),
    ("metadata_exists", meta_api),
    ("get_metadata_by_mid", meta_api),
    ("update_metadata_by_mid", meta_api),
    ("delete_metadata_by_mid", meta_api),
    ("delete_metadata", meta_api),
    ("update_meta_cache", meta_api),
    ("get_meta_sql", meta_api),
    ("wp_metadata_lazyloader", meta_api),
    // Core Post API (wp-includes/post.php).
    ("post_type_exists", post_api),
    ("is_post_type_hierarchical", post_api),
    ("get_post_type_object", post_api),
    ("add_post_type_support", post_api),
    ("remove_post_type_support", post_api),
    ("get_all_post_type_supports", post_api),
    ("get_post_types_by_support", post_api),
    ("register_post_status", post_api),
    ("get_post_status_object", post_api),
    ("get_post_stati", post_api),
    ("get_post_statuses", post_api),
    ("get_page_statuses", post_api),
    ("is_post_status_viewable", post_api),
    ("register_post_meta", post_api),
    ("unregister_post_meta", post_api),
    ("_count_posts_cache_key", post_api),
    ("get_post_mime_types", post_api),
    ("wp_match_mime_types", post_api),
    ("wp_post_mime_type_where", post_api),
    ("get_extended", post_api),
    ("_wp_relative_upload_path", post_api),
    ("_truncate_post_slug", post_api),
    ("get_page_children", post_api),
    ("get_page_hierarchy", post_api),
    ("_page_traverse_name", post_api),
    ("wp_resolve_post_date", post_api),
    ("wp_cache_set_posts_last_changed", post_api),
    ("sanitize_post_field", post_api),
    ("sanitize_post", post_api),
    ("get_post_field", post_api),
    ("get_post_status", post_api),
    ("get_post_type", post_api),
    ("get_post_mime_type", post_api),
    ("wp_get_post_parent_id", post_api),
    ("get_post_type_labels", post_api),
    ("get_attached_file", post_api),
    ("get_post_custom_keys", post_api),
    ("get_post_custom_values", post_api),
    ("get_enclosed", post_api),
    ("get_pung", post_api),
    ("get_page_uri", post_api),
    ("get_post_ancestors", post_api),
    ("get_to_ping", post_api),
    ("update_post_cache", post_api),
    ("wp_get_attachment_url", post_api),
    ("wp_get_original_image_url", post_api),
    ("clean_attachment_cache", post_api),
    ("update_postmeta_cache", post_api),
    ("wp_create_initial_post_meta", post_api),
    ("is_post_publicly_viewable", post_api),
    ("wp_transition_post_status", post_api),
    ("wp_get_attachment_caption", post_api),
    ("wp_get_attachment_metadata", post_api),
    ("wp_attachment_is", post_api),
    ("get_post_type_capabilities", post_api),
    ("register_post_type", post_type_api),
    ("unregister_post_type", post_type_api),
    ("create_initial_post_types", post_type_api),
    ("wpdb::_escape_identifier_value", post_type_api),
    ("wpdb::parse_db_host", post_type_api),
    ("wpdb::get_charset_collate", wpdb_api),
    ("wpdb::init_charset", wpdb_api),
    ("wpdb::get_blog_prefix", wpdb_api),
    ("wpdb::tables", wpdb_api),
    ("wpdb::set_prefix", wpdb_api),
    ("wpdb::set_blog_id", wpdb_api),
    ("wpdb::show_errors", wpdb_api),
    ("wpdb::hide_errors", wpdb_api),
    ("wpdb::suppress_errors", wpdb_api),
    ("wpdb::flush", wpdb_api),
    ("wpdb::print_error", wpdb_api),
    ("wpdb::bail", wpdb_api),
    ("wpdb::placeholder_escape", wpdb_api),
    ("wpdb::remove_placeholder_escape", wpdb_api),
    ("wpdb::process_field_formats", wpdb_api),
    ("wpdb::has_cap", wpdb_api),
    ("wpdb::supports_collation", wpdb_api),
    ("wpdb::db_version", wpdb_api),
    ("wpdb::check_database_version", wpdb_api),
    ("wpdb::timer_start", wpdb_api),
    ("wpdb::timer_stop", wpdb_api),
    ("wpdb::log_query", wpdb_api),
    ("wpdb::__get", wpdb_api),
    ("wpdb::__set", wpdb_api),
    ("wpdb::__isset", wpdb_api),
    ("wpdb::__unset", wpdb_api),
    ("wpdb::strip_invalid_text", wpdb_api),
    ("wpdb::get_caller", wpdb_api),
    ("wpdb::get_table_charset", wpdb_query),
    ("wpdb::get_col_charset", wpdb_query),
    ("wpdb::get_col_length", wpdb_query),
    ("wpdb::process_field_charsets", wpdb_query),
    ("wpdb::process_field_lengths", wpdb_query),
    ("wpdb::process_fields", wpdb_query),
    ("wpdb::check_safe_collation", wpdb_query),
    ("wpdb::strip_invalid_text_from_query", wpdb_query),
    ("wpdb::strip_invalid_text_for_column", wpdb_query),
    ("wpdb::get_var", wpdb_query),
    ("wpdb::get_row", wpdb_query),
    ("wpdb::get_col", wpdb_query),
    ("wpdb::get_results", wpdb_query),
    ("wpdb::insert", wpdb_query),
    ("wpdb::replace", wpdb_query),
    ("wpdb::_insert_replace_helper", wpdb_query),
    ("wpdb::update", wpdb_query),
    ("wpdb::delete", wpdb_query),
    ("wpdb::query", wpdb_query),
    ("wpdb::_do_query", wpdb_query),
    ("wpdb::set_sql_mode", wpdb_query),
    ("wpdb::set_charset", wpdb_query),
    ("wpdb::select", wpdb_query),
    ("wpdb::close", wpdb_query),
    ("wpdb::db_connect", wpdb_query),
    ("wpdb::check_connection", wpdb_query),
    ("wpdb::__construct", wpdb_query),
    ("wpdb::db_server_info", wpdb_query),
    ("wpdb::load_col_info", wpdb_query),
    ("wpdb::get_col_info", wpdb_query),
    ("add_rewrite_endpoint", post_type_api),
    ("WP_Rewrite::mod_rewrite_rules", post_type_api),
    ("WP_Rewrite::__construct", user_rewrite_api),
    ("WP_Rewrite::iis7_url_rewrite_rules", user_rewrite_api),
    ("WP_Rewrite::set_permalink_structure", user_rewrite_api),
    ("WP_Rewrite::set_category_base", user_rewrite_api),
    ("WP_Rewrite::set_tag_base", user_rewrite_api),
    ("WP_Rewrite::refresh_rewrite_rules", user_rewrite_api),
    ("WP_Rewrite::page_uri_index", user_rewrite_api),
    ("WP_User::__construct", user_rewrite_api),
    ("WP_User::__set", user_rewrite_api),
    ("WP_User::__unset", user_rewrite_api),
    ("WP_User::__call", user_rewrite_api),
    ("WP_User::_init_caps", user_rewrite_api),
    ("WP_User::for_blog", user_rewrite_api),
    ("WP_User::for_site", user_rewrite_api),
    ("WP_User::get_caps_data", user_rewrite_api),
    ("WP_User::get_site_id", user_rewrite_api),
    ("WP_User::level_reduction", user_rewrite_api),
    ("_wp_filter_taxonomy_base", post_type_api),
    ("_post_type_meta_capabilities", post_api),
    // Core Taxonomy API (wp-includes/taxonomy.php) + _get_custom_object_labels (post.php).
    ("taxonomy_exists", taxonomy_api),
    ("is_taxonomy_hierarchical", taxonomy_api),
    ("is_taxonomy_viewable", taxonomy_api),
    ("get_taxonomies", taxonomy_api),
    ("is_object_in_taxonomy", taxonomy_api),
    ("register_taxonomy", taxonomy_api),
    ("unregister_taxonomy", taxonomy_api),
    ("register_taxonomy_for_object_type", taxonomy_api),
    ("unregister_taxonomy_for_object_type", taxonomy_api),
    ("_get_custom_object_labels", taxonomy_api),
    ("get_taxonomy_labels", taxonomy_api),
    ("register_term_meta", taxonomy_api),
    ("unregister_term_meta", taxonomy_api),
    ("sanitize_term_field", taxonomy_api),
    ("sanitize_term", taxonomy_api),
    ("get_term_field", taxonomy_api),
    ("get_term_to_edit", taxonomy_api),
    ("term_is_ancestor_of", taxonomy_api),
    ("_get_term_children", taxonomy_api),
    ("wp_defer_term_counting", taxonomy_api),
    ("wp_cache_set_terms_last_changed", taxonomy_api),
    ("wp_check_term_meta_support_prefilter", taxonomy_api),
    ("wp_get_split_terms", taxonomy_api),
    ("wp_get_split_term", taxonomy_api),
    ("update_term_cache", taxonomy_api),
    ("wp_lazyload_term_meta", taxonomy_api),
    ("wp_queue_posts_for_term_meta_lazyload", taxonomy_api),
    ("create_initial_taxonomies", taxonomy_api),
    ("get_term", taxonomy_api),
    ("wp_get_term_taxonomy_parent_id", taxonomy_api),
    ("is_term_publicly_viewable", taxonomy_api),
    ("get_object_term_cache", taxonomy_api),
    ("clean_object_term_cache", taxonomy_api),
    // Core Comment API (wp-includes/comment.php, comment-template.php).
    ("get_comment_statuses", comment_api),
    ("get_default_comment_status", comment_api),
    ("separate_comments", comment_api),
    ("wp_get_comment_fields_max_lengths", comment_api),
    ("wp_check_comment_data_max_lengths", comment_api),
    ("wp_check_comment_disallowed_list", comment_api),
    ("privacy_ping_filter", comment_api),
    ("wp_should_disable_pings_for_environment", comment_api),
    (
        "wp_maybe_disable_xmlrpc_pingback_for_environment",
        comment_api,
    ),
    ("wp_cache_set_comments_last_changed", comment_api),
    ("wp_lazyload_comment_meta", comment_api),
    ("wp_throttle_comment_flood", comment_api),
    ("wp_transition_comment_status", comment_api),
    (
        "_clear_modified_cache_on_transition_comment_status",
        comment_api,
    ),
    ("_close_comments_for_old_post", comment_api),
    ("_close_comments_for_old_posts", comment_api),
    ("get_comment_pages_count", comment_api),
    ("wp_defer_comment_counting", comment_api),
    ("wp_update_comment_count", comment_api),
    ("wp_check_comment_flood", comment_api),
    ("check_comment_flood_db", comment_api),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Response::withStatus",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\ServerRequest::__construct",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\ServerRequest::getServerParams",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\ServerRequest::getUploadedFiles",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\ServerRequest::withUploadedFiles",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\ServerRequest::getCookieParams",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\ServerRequest::withCookieParams",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\ServerRequest::getQueryParams",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\ServerRequest::withQueryParams",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\ServerRequest::getParsedBody",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\ServerRequest::withParsedBody",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\ServerRequest::getAttributes",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\ServerRequest::getAttribute",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\ServerRequest::withAttribute",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\ServerRequest::withoutAttribute",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Stream::__construct",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Stream::create",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Stream::__destruct",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Stream::close",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Stream::detach",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Stream::getUri",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Stream::getSize",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Stream::tell",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Stream::eof",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Stream::isSeekable",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Stream::seek",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Stream::rewind",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Stream::isWritable",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Stream::write",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Stream::isReadable",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Stream::read",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Stream::getContents",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Stream::getMetadata",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Stream::openZvalStream",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\StreamTrait::__toString",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\UploadedFile::__construct",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\UploadedFile::validateActive",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\UploadedFile::getStream",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\UploadedFile::moveTo",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\UploadedFile::getSize",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\UploadedFile::getError",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\UploadedFile::getClientFilename",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\UploadedFile::getClientMediaType",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Factory\\Psr17Factory::createRequest",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Factory\\Psr17Factory::createResponse",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Factory\\Psr17Factory::createServerRequest",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Factory\\Psr17Factory::createStream",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Factory\\Psr17Factory::createStreamFromFile",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Factory\\Psr17Factory::createStreamFromResource",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Factory\\Psr17Factory::createUploadedFile",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Factory\\Psr17Factory::createUri",
        requests,
    ),
    ("SimplePie\\Enclosure::__construct", requests),
    ("SimplePie\\Enclosure::__toString", requests),
    ("SimplePie\\Enclosure::get_bitrate", requests),
    ("SimplePie\\Enclosure::get_caption", requests),
    ("SimplePie\\Enclosure::get_captions", requests),
    ("SimplePie\\Enclosure::get_category", requests),
    ("SimplePie\\Enclosure::get_categories", requests),
    ("SimplePie\\Enclosure::get_channels", requests),
    ("SimplePie\\Enclosure::get_copyright", requests),
    ("SimplePie\\Enclosure::get_credit", requests),
    ("SimplePie\\Enclosure::get_credits", requests),
    ("SimplePie\\Enclosure::get_description", requests),
    ("SimplePie\\Enclosure::get_duration", requests),
    ("SimplePie\\Enclosure::get_expression", requests),
    ("SimplePie\\Enclosure::get_extension", requests),
    ("SimplePie\\Enclosure::get_framerate", requests),
    ("SimplePie\\Enclosure::get_handler", requests),
    ("SimplePie\\Enclosure::get_hash", requests),
    ("SimplePie\\Enclosure::get_hashes", requests),
    ("SimplePie\\Enclosure::get_height", requests),
    ("SimplePie\\Enclosure::get_language", requests),
    ("SimplePie\\Enclosure::get_keyword", requests),
    ("SimplePie\\Enclosure::get_keywords", requests),
    ("SimplePie\\Enclosure::get_length", requests),
    ("SimplePie\\Enclosure::get_link", requests),
    ("SimplePie\\Enclosure::get_medium", requests),
    ("SimplePie\\Enclosure::get_player", requests),
    ("SimplePie\\Enclosure::get_rating", requests),
    ("SimplePie\\Enclosure::get_ratings", requests),
    ("SimplePie\\Enclosure::get_restriction", requests),
    ("SimplePie\\Enclosure::get_restrictions", requests),
    ("SimplePie\\Enclosure::get_sampling_rate", requests),
    ("SimplePie\\Enclosure::get_size", requests),
    ("SimplePie\\Enclosure::get_thumbnail", requests),
    ("SimplePie\\Enclosure::get_thumbnails", requests),
    ("SimplePie\\Enclosure::get_title", requests),
    ("SimplePie\\Enclosure::get_type", requests),
    ("SimplePie\\Enclosure::get_width", requests),
    ("SimplePie\\Enclosure::native_embed", requests),
    ("SimplePie\\Enclosure::embed", requests),
    ("SimplePie\\Enclosure::get_real_type", requests),
    (
        "WordPress\\AiClient\\Common\\AbstractEnum::__construct",
        requests,
    ),
    ("WordPress\\AiClient\\Common\\AbstractEnum::__get", requests),
    ("WordPress\\AiClient\\Common\\AbstractEnum::__set", requests),
    ("WordPress\\AiClient\\Common\\AbstractEnum::from", requests),
    (
        "WordPress\\AiClient\\Common\\AbstractEnum::tryFrom",
        requests,
    ),
    ("WordPress\\AiClient\\Common\\AbstractEnum::cases", requests),
    (
        "WordPress\\AiClient\\Common\\AbstractEnum::equals",
        requests,
    ),
    ("WordPress\\AiClient\\Common\\AbstractEnum::is", requests),
    (
        "WordPress\\AiClient\\Common\\AbstractEnum::getValues",
        requests,
    ),
    (
        "WordPress\\AiClient\\Common\\AbstractEnum::isValidValue",
        requests,
    ),
    (
        "WordPress\\AiClient\\Common\\AbstractEnum::getInstance",
        requests,
    ),
    (
        "WordPress\\AiClient\\Common\\AbstractEnum::getConstants",
        requests,
    ),
    (
        "WordPress\\AiClient\\Common\\AbstractEnum::determineClassEnumerations",
        requests,
    ),
    (
        "WordPress\\AiClient\\Common\\AbstractEnum::__call",
        requests,
    ),
    (
        "WordPress\\AiClient\\Common\\AbstractEnum::__callStatic",
        requests,
    ),
    (
        "WordPress\\AiClient\\Common\\AbstractEnum::camelCaseToConstant",
        requests,
    ),
    (
        "WordPress\\AiClient\\Common\\AbstractEnum::__toString",
        requests,
    ),
    (
        "WordPress\\AiClient\\Common\\AbstractEnum::jsonSerialize",
        requests,
    ),
    (
        "WordPress\\AiClient\\Common\\AbstractDataTransferObject::validateFromArrayData",
        requests,
    ),
    (
        "WordPress\\AiClient\\Common\\AbstractDataTransferObject::isArrayShape",
        requests,
    ),
    (
        "WordPress\\AiClient\\Common\\AbstractDataTransferObject::jsonSerialize",
        requests,
    ),
    (
        "WordPress\\AiClient\\Common\\AbstractDataTransferObject::convertEmptyArraysToObjects",
        requests,
    ),
    (
        "WordPress\\AiClient\\Common\\Exception\\TokenLimitReachedException::__construct",
        requests,
    ),
    (
        "WordPress\\AiClient\\Common\\Exception\\TokenLimitReachedException::getMaxTokens",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\Enums\\HttpMethodEnum::isIdempotent",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\Enums\\HttpMethodEnum::hasBody",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\Enums\\RequestAuthenticationMethod::getImplementationClass",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\Enums\\OptionEnum::determineClassEnumerations",
        requests,
    ),
    (
        "WordPress\\AiClient\\Tools\\DTO\\FunctionDeclaration::__construct",
        requests,
    ),
    (
        "WordPress\\AiClient\\Tools\\DTO\\FunctionDeclaration::getName",
        requests,
    ),
    (
        "WordPress\\AiClient\\Tools\\DTO\\FunctionDeclaration::getDescription",
        requests,
    ),
    (
        "WordPress\\AiClient\\Tools\\DTO\\FunctionDeclaration::getParameters",
        requests,
    ),
    (
        "WordPress\\AiClient\\Tools\\DTO\\FunctionDeclaration::getJsonSchema",
        requests,
    ),
    (
        "WordPress\\AiClient\\Tools\\DTO\\FunctionDeclaration::toArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Tools\\DTO\\FunctionDeclaration::fromArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Tools\\DTO\\FunctionCall::__construct",
        requests,
    ),
    (
        "WordPress\\AiClient\\Tools\\DTO\\FunctionCall::getId",
        requests,
    ),
    (
        "WordPress\\AiClient\\Tools\\DTO\\FunctionCall::getName",
        requests,
    ),
    (
        "WordPress\\AiClient\\Tools\\DTO\\FunctionCall::getArgs",
        requests,
    ),
    (
        "WordPress\\AiClient\\Tools\\DTO\\FunctionCall::getJsonSchema",
        requests,
    ),
    (
        "WordPress\\AiClient\\Tools\\DTO\\FunctionCall::toArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Tools\\DTO\\FunctionCall::fromArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Tools\\DTO\\FunctionResponse::__construct",
        requests,
    ),
    (
        "WordPress\\AiClient\\Tools\\DTO\\FunctionResponse::getId",
        requests,
    ),
    (
        "WordPress\\AiClient\\Tools\\DTO\\FunctionResponse::getName",
        requests,
    ),
    (
        "WordPress\\AiClient\\Tools\\DTO\\FunctionResponse::getResponse",
        requests,
    ),
    (
        "WordPress\\AiClient\\Tools\\DTO\\FunctionResponse::getJsonSchema",
        requests,
    ),
    (
        "WordPress\\AiClient\\Tools\\DTO\\FunctionResponse::toArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Tools\\DTO\\FunctionResponse::fromArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Tools\\DTO\\WebSearch::__construct",
        requests,
    ),
    (
        "WordPress\\AiClient\\Tools\\DTO\\WebSearch::getAllowedDomains",
        requests,
    ),
    (
        "WordPress\\AiClient\\Tools\\DTO\\WebSearch::getDisallowedDomains",
        requests,
    ),
    (
        "WordPress\\AiClient\\Tools\\DTO\\WebSearch::getJsonSchema",
        requests,
    ),
    (
        "WordPress\\AiClient\\Tools\\DTO\\WebSearch::toArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Tools\\DTO\\WebSearch::fromArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Files\\ValueObjects\\MimeType::__construct",
        requests,
    ),
    (
        "WordPress\\AiClient\\Files\\ValueObjects\\MimeType::isValid",
        requests,
    ),
    (
        "WordPress\\AiClient\\Files\\ValueObjects\\MimeType::fromExtension",
        requests,
    ),
    (
        "WordPress\\AiClient\\Files\\ValueObjects\\MimeType::toExtension",
        requests,
    ),
    (
        "WordPress\\AiClient\\Files\\ValueObjects\\MimeType::isType",
        requests,
    ),
    (
        "WordPress\\AiClient\\Files\\ValueObjects\\MimeType::isImage",
        requests,
    ),
    (
        "WordPress\\AiClient\\Files\\ValueObjects\\MimeType::isAudio",
        requests,
    ),
    (
        "WordPress\\AiClient\\Files\\ValueObjects\\MimeType::isVideo",
        requests,
    ),
    (
        "WordPress\\AiClient\\Files\\ValueObjects\\MimeType::isText",
        requests,
    ),
    (
        "WordPress\\AiClient\\Files\\ValueObjects\\MimeType::isDocument",
        requests,
    ),
    (
        "WordPress\\AiClient\\Files\\ValueObjects\\MimeType::equals",
        requests,
    ),
    (
        "WordPress\\AiClient\\Files\\ValueObjects\\MimeType::__toString",
        requests,
    ),
    (
        "WordPress\\AiClient\\Files\\DTO\\File::__construct",
        requests,
    ),
    (
        "WordPress\\AiClient\\Files\\DTO\\File::detectAndProcessFile",
        requests,
    ),
    ("WordPress\\AiClient\\Files\\DTO\\File::isUrl", requests),
    (
        "WordPress\\AiClient\\Files\\DTO\\File::convertFileToBase64",
        requests,
    ),
    (
        "WordPress\\AiClient\\Files\\DTO\\File::getFileType",
        requests,
    ),
    ("WordPress\\AiClient\\Files\\DTO\\File::isInline", requests),
    ("WordPress\\AiClient\\Files\\DTO\\File::isRemote", requests),
    ("WordPress\\AiClient\\Files\\DTO\\File::getUrl", requests),
    (
        "WordPress\\AiClient\\Files\\DTO\\File::getBase64Data",
        requests,
    ),
    (
        "WordPress\\AiClient\\Files\\DTO\\File::getDataUri",
        requests,
    ),
    (
        "WordPress\\AiClient\\Files\\DTO\\File::getMimeType",
        requests,
    ),
    (
        "WordPress\\AiClient\\Files\\DTO\\File::getMimeTypeObject",
        requests,
    ),
    ("WordPress\\AiClient\\Files\\DTO\\File::isVideo", requests),
    ("WordPress\\AiClient\\Files\\DTO\\File::isImage", requests),
    ("WordPress\\AiClient\\Files\\DTO\\File::isAudio", requests),
    ("WordPress\\AiClient\\Files\\DTO\\File::isText", requests),
    (
        "WordPress\\AiClient\\Files\\DTO\\File::isDocument",
        requests,
    ),
    (
        "WordPress\\AiClient\\Files\\DTO\\File::isMimeType",
        requests,
    ),
    (
        "WordPress\\AiClient\\Files\\DTO\\File::determineMimeType",
        requests,
    ),
    (
        "WordPress\\AiClient\\Files\\DTO\\File::getJsonSchema",
        requests,
    ),
    ("WordPress\\AiClient\\Files\\DTO\\File::toArray", requests),
    ("WordPress\\AiClient\\Files\\DTO\\File::fromArray", requests),
    ("WordPress\\AiClient\\Files\\DTO\\File::__clone", requests),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::setOutputModalities",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::getOutputModalities",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::setSystemInstruction",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::getSystemInstruction",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::setCandidateCount",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::getCandidateCount",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::setMaxTokens",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::getMaxTokens",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::setTemperature",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::getTemperature",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::setTopP",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::getTopP",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::setTopK",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::getTopK",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::setStopSequences",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::getStopSequences",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::setPresencePenalty",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::getPresencePenalty",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::setFrequencyPenalty",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::getFrequencyPenalty",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::setLogprobs",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::getLogprobs",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::setTopLogprobs",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::getTopLogprobs",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::setFunctionDeclarations",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::getFunctionDeclarations",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::setWebSearch",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::getWebSearch",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::setOutputFileType",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::getOutputFileType",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::setOutputMimeType",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::getOutputMimeType",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::setOutputSchema",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::getOutputSchema",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::validateMediaOrientationAspectRatioCompatibility",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::setOutputMediaOrientation",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::getOutputMediaOrientation",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::setOutputMediaAspectRatio",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::getOutputMediaAspectRatio",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::setOutputSpeechVoice",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::getOutputSpeechVoice",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::setCustomOption",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::setCustomOptions",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::getCustomOptions",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::getJsonSchema",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::toArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::fromArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelConfig::__clone",
        requests,
    ),
    ("SimplePie\\Item::__construct", requests),
    ("SimplePie\\Item::set_registry", requests),
    ("SimplePie\\Item::__toString", requests),
    ("SimplePie\\Item::get_item_tags", requests),
    ("SimplePie\\Item::get_base", requests),
    ("SimplePie\\Item::sanitize", requests),
    ("SimplePie\\Item::get_feed", requests),
    ("SimplePie\\Item::get_id", requests),
    ("SimplePie\\Item::get_title", requests),
    ("SimplePie\\Item::get_description", requests),
    ("SimplePie\\Item::get_content", requests),
    ("SimplePie\\Item::get_thumbnail", requests),
    ("SimplePie\\Item::get_category", requests),
    ("SimplePie\\Item::get_categories", requests),
    ("SimplePie\\Item::get_author", requests),
    ("SimplePie\\Item::get_authors", requests),
    ("SimplePie\\Item::get_contributor", requests),
    ("SimplePie\\Item::get_contributors", requests),
    ("SimplePie\\Item::get_copyright", requests),
    ("SimplePie\\Item::get_date", requests),
    ("SimplePie\\Item::get_updated_date", requests),
    ("SimplePie\\Item::get_local_date", requests),
    ("SimplePie\\Item::get_gmdate", requests),
    ("SimplePie\\Item::get_updated_gmdate", requests),
    ("SimplePie\\Item::get_permalink", requests),
    ("SimplePie\\Item::get_link", requests),
    ("SimplePie\\Item::get_links", requests),
    ("SimplePie\\Item::get_enclosure", requests),
    ("SimplePie\\Item::get_enclosures", requests),
    ("SimplePie\\Item::get_latitude", requests),
    ("SimplePie\\Item::get_longitude", requests),
    ("SimplePie\\Item::get_source", requests),
    ("SimplePie\\Item::set_sanitize", requests),
    ("SimplePie\\Source::__construct", requests),
    ("SimplePie\\Source::set_registry", requests),
    ("SimplePie\\Source::__toString", requests),
    ("SimplePie\\Source::get_source_tags", requests),
    ("SimplePie\\Source::get_base", requests),
    ("SimplePie\\Source::sanitize", requests),
    ("SimplePie\\Source::get_item", requests),
    ("SimplePie\\Source::get_title", requests),
    ("SimplePie\\Source::get_category", requests),
    ("SimplePie\\Source::get_categories", requests),
    ("SimplePie\\Source::get_author", requests),
    ("SimplePie\\Source::get_authors", requests),
    ("SimplePie\\Source::get_contributor", requests),
    ("SimplePie\\Source::get_contributors", requests),
    ("SimplePie\\Source::get_link", requests),
    ("SimplePie\\Source::get_permalink", requests),
    ("SimplePie\\Source::get_links", requests),
    ("SimplePie\\Source::get_description", requests),
    ("SimplePie\\Source::get_copyright", requests),
    ("SimplePie\\Source::get_language", requests),
    ("SimplePie\\Source::get_latitude", requests),
    ("SimplePie\\Source::get_longitude", requests),
    ("SimplePie\\Source::get_image_url", requests),
    ("SimplePie\\Parser::set_registry", requests),
    ("SimplePie\\Parser::parse", requests),
    ("SimplePie\\Parser::get_error_code", requests),
    ("SimplePie\\Parser::get_error_string", requests),
    ("SimplePie\\Parser::get_current_line", requests),
    ("SimplePie\\Parser::get_current_column", requests),
    ("SimplePie\\Parser::get_current_byte", requests),
    ("SimplePie\\Parser::get_data", requests),
    ("SimplePie\\Parser::tag_open", requests),
    ("SimplePie\\Parser::cdata", requests),
    ("SimplePie\\Parser::tag_close", requests),
    ("SimplePie\\Parser::split_ns", requests),
    (
        "WordPress\\AiClient\\Providers\\ProviderRegistry::registerProvider",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\ProviderRegistry::getRegisteredProviderIds",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\ProviderRegistry::hasProvider",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\ProviderRegistry::getProviderClassName",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\ProviderRegistry::getProviderId",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\ProviderRegistry::isProviderConfigured",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\ProviderRegistry::findModelsMetadataForSupport",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\ProviderRegistry::findProviderModelsMetadataForSupport",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\ProviderRegistry::getProviderModel",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\ProviderRegistry::bindModelDependencies",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\ProviderRegistry::setHttpTransporter",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\ProviderRegistry::setProviderRequestAuthentication",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\ProviderRegistry::getProviderRequestAuthentication",
        requests,
    ),
    ("WordPress\\AiClient\\AiClient::defaultRegistry", requests),
    (
        "WordPress\\AiClient\\AiClient::setEventDispatcher",
        requests,
    ),
    (
        "WordPress\\AiClient\\AiClient::getEventDispatcher",
        requests,
    ),
    ("WordPress\\AiClient\\AiClient::setCache", requests),
    ("WordPress\\AiClient\\AiClient::getCache", requests),
    ("WordPress\\AiClient\\AiClient::isConfigured", requests),
    ("WordPress\\AiClient\\AiClient::prompt", requests),
    ("WordPress\\AiClient\\AiClient::message", requests),
    ("WordPress\\AiClient\\AiClient::generateResult", requests),
    (
        "WordPress\\AiClient\\AiClient::generateTextResult",
        requests,
    ),
    (
        "WordPress\\AiClient\\AiClient::generateImageResult",
        requests,
    ),
    (
        "WordPress\\AiClient\\AiClient::convertTextToSpeechResult",
        requests,
    ),
    (
        "WordPress\\AiClient\\AiClient::generateSpeechResult",
        requests,
    ),
    (
        "WordPress\\AiClient\\AiClient::generateVideoResult",
        requests,
    ),
    ("SimplePie\\Parse\\Date::__construct", requests),
    ("SimplePie\\Parse\\Date::get", requests),
    ("SimplePie\\Parse\\Date::parse", requests),
    ("SimplePie\\Parse\\Date::add_callback", requests),
    ("SimplePie\\Parse\\Date::date_w3cdtf", requests),
    ("SimplePie\\Parse\\Date::remove_rfc2822_comments", requests),
    ("SimplePie\\Parse\\Date::date_rfc2822", requests),
    ("SimplePie\\Parse\\Date::date_rfc850", requests),
    ("SimplePie\\Parse\\Date::date_asctime", requests),
    ("SimplePie\\Parse\\Date::date_strtotime", requests),
    ("SimplePie_Decode_HTML_Entities::__construct", requests),
    ("SimplePie_Decode_HTML_Entities::parse", requests),
    ("SimplePie_Decode_HTML_Entities::consume", requests),
    ("SimplePie_Decode_HTML_Entities::consume_range", requests),
    ("SimplePie_Decode_HTML_Entities::unconsume", requests),
    ("SimplePie_Decode_HTML_Entities::entity", requests),
    ("SimplePie\\HTTP\\FileClient::__construct", requests),
    ("SimplePie\\HTTP\\FileClient::request", requests),
    ("SimplePie\\HTTP\\Psr18Client::__construct", requests),
    ("SimplePie\\HTTP\\Psr18Client::getHttpClient", requests),
    ("SimplePie\\HTTP\\Psr18Client::getRequestFactory", requests),
    ("SimplePie\\HTTP\\Psr18Client::getUriFactory", requests),
    ("SimplePie\\HTTP\\Psr18Client::request", requests),
    ("SimplePie\\Misc::parse_date", requests),
    ("SimplePie\\Misc::entities_decode", requests),
    ("SimplePie\\Misc::get_element", requests),
    ("SimplePie\\Misc::silence_errors", requests),
    ("SimplePie\\Registry::__construct", requests),
    ("SimplePie\\Registry::register", requests),
    ("SimplePie\\Registry::get_class", requests),
    ("SimplePie\\Registry::create", requests),
    ("SimplePie\\Sanitize::__construct", requests),
    ("SimplePie\\Sanitize::remove_div", requests),
    ("SimplePie\\Sanitize::set_image_handler", requests),
    ("SimplePie\\Sanitize::set_registry", requests),
    ("SimplePie\\Sanitize::pass_cache_data", requests),
    ("SimplePie\\Sanitize::pass_file_data", requests),
    ("SimplePie\\Sanitize::strip_htmltags", requests),
    ("SimplePie\\Sanitize::encode_instead_of_strip", requests),
    ("SimplePie\\Sanitize::rename_attributes", requests),
    ("SimplePie\\Sanitize::strip_attributes", requests),
    ("SimplePie\\Sanitize::add_attributes", requests),
    ("SimplePie\\Sanitize::strip_comments", requests),
    ("SimplePie\\Sanitize::set_output_encoding", requests),
    ("SimplePie\\Sanitize::set_url_replacements", requests),
    ("SimplePie\\Sanitize::set_https_domains", requests),
    ("SimplePie\\Sanitize::is_https_domain", requests),
    ("SimplePie\\Sanitize::https_url", requests),
    ("SimplePie\\Cache::__construct", requests),
    ("SimplePie\\Cache::get_handler", requests),
    ("SimplePie\\Cache::create", requests),
    ("SimplePie\\Cache::register", requests),
    ("SimplePie\\Cache::parse_URL", requests),
    ("SimplePie\\Cache\\File::__construct", requests),
    ("SimplePie\\Cache\\File::save", requests),
    ("SimplePie\\Cache\\File::load", requests),
    ("SimplePie\\Cache\\File::mtime", requests),
    ("SimplePie\\Cache\\File::touch", requests),
    ("SimplePie\\Cache\\File::unlink", requests),
    (
        "SimplePie\\Cache\\CallableNameFilter::__construct",
        requests,
    ),
    ("SimplePie\\Cache\\CallableNameFilter::filter", requests),
    ("SimplePie\\Cache\\BaseDataCache::__construct", requests),
    ("SimplePie\\Cache\\BaseDataCache::get_data", requests),
    ("SimplePie\\Cache\\BaseDataCache::set_data", requests),
    ("SimplePie\\Cache\\BaseDataCache::delete_data", requests),
    ("SimplePie\\Cache\\Psr16::__construct", requests),
    ("SimplePie\\Cache\\Psr16::get_data", requests),
    ("SimplePie\\Cache\\Psr16::set_data", requests),
    ("SimplePie\\Cache\\Psr16::delete_data", requests),
    ("SimplePie\\File::__construct", requests),
    ("SimplePie\\File::get_permanent_uri", requests),
    ("SimplePie\\File::get_final_requested_uri", requests),
    ("SimplePie\\File::get_status_code", requests),
    ("SimplePie\\File::get_headers", requests),
    ("SimplePie\\File::has_header", requests),
    ("SimplePie\\File::get_header", requests),
    ("SimplePie\\File::with_header", requests),
    ("SimplePie\\File::get_header_line", requests),
    ("SimplePie\\File::get_body_content", requests),
    ("SimplePie\\File::maybe_update_headers", requests),
    ("SimplePie\\File::set_headers", requests),
    ("SimplePie\\File::flatten_headers", requests),
    ("SimplePie\\File::fromResponse", requests),
    ("SimplePie\\HTTP\\RawTextResponse::__construct", requests),
    (
        "SimplePie\\HTTP\\RawTextResponse::get_permanent_uri",
        requests,
    ),
    (
        "SimplePie\\HTTP\\RawTextResponse::get_final_requested_uri",
        requests,
    ),
    (
        "SimplePie\\HTTP\\RawTextResponse::get_status_code",
        requests,
    ),
    ("SimplePie\\HTTP\\RawTextResponse::get_headers", requests),
    ("SimplePie\\HTTP\\RawTextResponse::has_header", requests),
    ("SimplePie\\HTTP\\RawTextResponse::get_header", requests),
    ("SimplePie\\HTTP\\RawTextResponse::with_header", requests),
    (
        "SimplePie\\HTTP\\RawTextResponse::get_header_line",
        requests,
    ),
    (
        "SimplePie\\HTTP\\RawTextResponse::get_body_content",
        requests,
    ),
    ("SimplePie\\HTTP\\Psr7Response::__construct", requests),
    ("SimplePie\\HTTP\\Psr7Response::get_permanent_uri", requests),
    (
        "SimplePie\\HTTP\\Psr7Response::get_final_requested_uri",
        requests,
    ),
    ("SimplePie\\HTTP\\Psr7Response::get_status_code", requests),
    ("SimplePie\\HTTP\\Psr7Response::get_headers", requests),
    ("SimplePie\\HTTP\\Psr7Response::has_header", requests),
    ("SimplePie\\HTTP\\Psr7Response::get_header", requests),
    ("SimplePie\\HTTP\\Psr7Response::with_header", requests),
    ("SimplePie\\HTTP\\Psr7Response::get_header_line", requests),
    ("SimplePie\\HTTP\\Psr7Response::get_body_content", requests),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::__construct",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::__clone",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::withText",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::withFile",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::withFunctionResponse",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::withMessageParts",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::withHistory",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::usingModel",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::usingModelPreference",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::usingModelConfig",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::usingProvider",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::usingSystemInstruction",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::usingMaxTokens",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::usingTemperature",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::usingTopP",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::usingTopK",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::usingStopSequences",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::usingCandidateCount",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::usingFunctionDeclarations",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::usingPresencePenalty",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::usingFrequencyPenalty",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::usingWebSearch",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::usingRequestOptions",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::usingTopLogprobs",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::asOutputMimeType",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::asOutputSchema",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::asOutputModalities",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::asOutputFileType",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::asOutputMediaOrientation",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::asOutputMediaAspectRatio",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::asOutputSpeechVoice",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::asJsonResponse",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::inferCapabilityFromOutputModalities",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::appendPartToMessages",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::normalizePreferenceIdentifier",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::createProviderModelPreferenceKey",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::createModelPreferenceKey",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::parseMessage",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::validateMessages",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::isMessagesList",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\PromptBuilder::includeOutputModalities",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\RequiredOption::__construct",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\RequiredOption::getName",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\RequiredOption::getValue",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\RequiredOption::getJsonSchema",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\RequiredOption::toArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\RequiredOption::fromArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\SupportedOption::__construct",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\SupportedOption::getName",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\SupportedOption::isSupportedValue",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\SupportedOption::normalizeValue",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\SupportedOption::normalizeArrayForComparison",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\SupportedOption::getSupportedValues",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\SupportedOption::getJsonSchema",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\SupportedOption::toArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\SupportedOption::fromArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelMetadata::__construct",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelMetadata::getId",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelMetadata::getName",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelMetadata::getSupportedCapabilities",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelMetadata::getSupportedOptions",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelMetadata::getJsonSchema",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelMetadata::toArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelMetadata::fromArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelMetadata::__clone",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\DTO\\ProviderMetadata::__construct",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\DTO\\ProviderMetadata::getId",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\DTO\\ProviderMetadata::getName",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\DTO\\ProviderMetadata::getDescription",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\DTO\\ProviderMetadata::getType",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\DTO\\ProviderMetadata::getCredentialsUrl",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\DTO\\ProviderMetadata::getAuthenticationMethod",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\DTO\\ProviderMetadata::getLogoPath",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\DTO\\ProviderMetadata::getJsonSchema",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\DTO\\ProviderMetadata::toArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\DTO\\ProviderMetadata::fromArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\DTO\\ProviderModelsMetadata::__construct",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\DTO\\ProviderModelsMetadata::__clone",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\DTO\\ProviderModelsMetadata::getProvider",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\DTO\\ProviderModelsMetadata::getModels",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\DTO\\ProviderModelsMetadata::getJsonSchema",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\DTO\\ProviderModelsMetadata::toArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\DTO\\ProviderModelsMetadata::fromArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\TokenUsage::__construct",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\TokenUsage::getPromptTokens",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\TokenUsage::getCompletionTokens",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\TokenUsage::getTotalTokens",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\TokenUsage::getThoughtTokens",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\TokenUsage::getJsonSchema",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\TokenUsage::toArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\TokenUsage::fromArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Messages\\DTO\\MessagePart::__construct",
        requests,
    ),
    (
        "WordPress\\AiClient\\Messages\\DTO\\MessagePart::getChannel",
        requests,
    ),
    (
        "WordPress\\AiClient\\Messages\\DTO\\MessagePart::getType",
        requests,
    ),
    (
        "WordPress\\AiClient\\Messages\\DTO\\MessagePart::getThoughtSignature",
        requests,
    ),
    (
        "WordPress\\AiClient\\Messages\\DTO\\MessagePart::getText",
        requests,
    ),
    (
        "WordPress\\AiClient\\Messages\\DTO\\MessagePart::getFile",
        requests,
    ),
    (
        "WordPress\\AiClient\\Messages\\DTO\\MessagePart::getFunctionCall",
        requests,
    ),
    (
        "WordPress\\AiClient\\Messages\\DTO\\MessagePart::getFunctionResponse",
        requests,
    ),
    (
        "WordPress\\AiClient\\Messages\\DTO\\MessagePart::getJsonSchema",
        requests,
    ),
    (
        "WordPress\\AiClient\\Messages\\DTO\\MessagePart::toArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Messages\\DTO\\MessagePart::fromArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Messages\\DTO\\MessagePart::__clone",
        requests,
    ),
    (
        "WordPress\\AiClient\\Messages\\DTO\\Message::__construct",
        requests,
    ),
    (
        "WordPress\\AiClient\\Messages\\DTO\\Message::getRole",
        requests,
    ),
    (
        "WordPress\\AiClient\\Messages\\DTO\\Message::getParts",
        requests,
    ),
    (
        "WordPress\\AiClient\\Messages\\DTO\\Message::withPart",
        requests,
    ),
    (
        "WordPress\\AiClient\\Messages\\DTO\\Message::validateParts",
        requests,
    ),
    (
        "WordPress\\AiClient\\Messages\\DTO\\Message::getJsonSchema",
        requests,
    ),
    (
        "WordPress\\AiClient\\Messages\\DTO\\Message::toArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Messages\\DTO\\Message::fromArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Messages\\DTO\\Message::__clone",
        requests,
    ),
    (
        "WordPress\\AiClient\\Messages\\DTO\\ModelMessage::__construct",
        requests,
    ),
    (
        "WordPress\\AiClient\\Messages\\DTO\\UserMessage::__construct",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\Candidate::__construct",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\Candidate::getMessage",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\Candidate::getFinishReason",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\Candidate::getJsonSchema",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\Candidate::toArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\Candidate::fromArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\Candidate::__clone",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult::__construct",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult::getId",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult::getCandidates",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult::getTokenUsage",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult::getProviderMetadata",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult::getModelMetadata",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult::getAdditionalData",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult::getCandidateCount",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult::hasMultipleCandidates",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult::toText",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult::toFile",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult::toImageFile",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult::toAudioFile",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult::toVideoFile",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult::toMessage",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult::toTexts",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult::toFiles",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult::toImageFiles",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult::toAudioFiles",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult::toVideoFiles",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult::toMessages",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult::getJsonSchema",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult::toArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult::fromArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Results\\DTO\\GenerativeAiResult::__clone",
        requests,
    ),
    (
        "WordPress\\AiClient\\Operations\\DTO\\GenerativeAiOperation::__construct",
        requests,
    ),
    (
        "WordPress\\AiClient\\Operations\\DTO\\GenerativeAiOperation::__clone",
        requests,
    ),
    (
        "WordPress\\AiClient\\Operations\\DTO\\GenerativeAiOperation::getId",
        requests,
    ),
    (
        "WordPress\\AiClient\\Operations\\DTO\\GenerativeAiOperation::getState",
        requests,
    ),
    (
        "WordPress\\AiClient\\Operations\\DTO\\GenerativeAiOperation::getResult",
        requests,
    ),
    (
        "WordPress\\AiClient\\Operations\\DTO\\GenerativeAiOperation::getJsonSchema",
        requests,
    ),
    (
        "WordPress\\AiClient\\Operations\\DTO\\GenerativeAiOperation::toArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Operations\\DTO\\GenerativeAiOperation::fromArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelRequirements::__construct",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelRequirements::getRequiredCapabilities",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelRequirements::getRequiredOptions",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelRequirements::areMetBy",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelRequirements::fromPromptData",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelRequirements::toRequiredOptions",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelRequirements::includeInRequiredOptions",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelRequirements::getJsonSchema",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelRequirements::toArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Models\\DTO\\ModelRequirements::fromArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\MessageBuilder::__construct",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\MessageBuilder::__clone",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\MessageBuilder::usingRole",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\MessageBuilder::usingUserRole",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\MessageBuilder::usingModelRole",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\MessageBuilder::withText",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\MessageBuilder::withFile",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\MessageBuilder::withFunctionCall",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\MessageBuilder::withFunctionResponse",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\MessageBuilder::withMessageParts",
        requests,
    ),
    (
        "WordPress\\AiClient\\Builders\\MessageBuilder::get",
        requests,
    ),
    (
        "WordPress\\AiClient\\Events\\BeforeGenerateResultEvent::__construct",
        requests,
    ),
    (
        "WordPress\\AiClient\\Events\\BeforeGenerateResultEvent::getMessages",
        requests,
    ),
    (
        "WordPress\\AiClient\\Events\\BeforeGenerateResultEvent::getModel",
        requests,
    ),
    (
        "WordPress\\AiClient\\Events\\BeforeGenerateResultEvent::getCapability",
        requests,
    ),
    (
        "WordPress\\AiClient\\Events\\BeforeGenerateResultEvent::__clone",
        requests,
    ),
    (
        "WordPress\\AiClient\\Events\\AfterGenerateResultEvent::__construct",
        requests,
    ),
    (
        "WordPress\\AiClient\\Events\\AfterGenerateResultEvent::getMessages",
        requests,
    ),
    (
        "WordPress\\AiClient\\Events\\AfterGenerateResultEvent::getModel",
        requests,
    ),
    (
        "WordPress\\AiClient\\Events\\AfterGenerateResultEvent::getCapability",
        requests,
    ),
    (
        "WordPress\\AiClient\\Events\\AfterGenerateResultEvent::getResult",
        requests,
    ),
    (
        "WordPress\\AiClient\\Events\\AfterGenerateResultEvent::__clone",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\Collections\\HeadersCollection::__construct",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\Collections\\HeadersCollection::get",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\Collections\\HeadersCollection::getAll",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\Collections\\HeadersCollection::getAsString",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\Collections\\HeadersCollection::has",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\Collections\\HeadersCollection::set",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\Collections\\HeadersCollection::withHeader",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\RequestOptions::setTimeout",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\RequestOptions::setConnectTimeout",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\RequestOptions::setMaxRedirects",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\RequestOptions::getTimeout",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\RequestOptions::getConnectTimeout",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\RequestOptions::allowsRedirects",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\RequestOptions::getMaxRedirects",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\RequestOptions::toArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\RequestOptions::fromArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\RequestOptions::getJsonSchema",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\RequestOptions::validateTimeout",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Request::__construct",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Request::__clone",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Request::getMethod",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Request::getUri",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Request::getHeaders",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Request::getHeader",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Request::getHeaderAsString",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Request::hasHeader",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Request::getBody",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Request::getContentType",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Request::withHeader",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Request::withData",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Request::getData",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Request::getOptions",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Request::withOptions",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Request::getJsonSchema",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Request::toArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Request::fromArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Request::fromPsrRequest",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Response::__construct",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Response::__clone",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Response::getStatusCode",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Response::getHeaders",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Response::getHeader",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Response::getHeaderAsString",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Response::getBody",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Response::hasHeader",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Response::isSuccessful",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Response::getData",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Response::getJsonSchema",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Response::toArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\Response::fromArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\ApiKeyRequestAuthentication::__construct",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\ApiKeyRequestAuthentication::authenticateRequest",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\ApiKeyRequestAuthentication::getApiKey",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\ApiKeyRequestAuthentication::toArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\ApiKeyRequestAuthentication::fromArray",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\DTO\\ApiKeyRequestAuthentication::getJsonSchema",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\Exception\\ClientException::getRequest",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\Exception\\ClientException::fromClientErrorResponse",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\Exception\\NetworkException::getRequest",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\Exception\\NetworkException::fromPsr18NetworkException",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\Exception\\RedirectException::fromRedirectResponse",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\Exception\\ResponseException::fromMissingData",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\Exception\\ResponseException::fromInvalidData",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\Exception\\ServerException::fromServerErrorResponse",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\Util\\ErrorMessageExtractor::extractFromResponseData",
        requests,
    ),
    (
        "WordPress\\AiClient\\Providers\\Http\\Util\\ResponseUtil::throwIfNotSuccessful",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Response::getReasonPhrase",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Response::getStatusCode",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Response::__construct",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Request::__construct",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\RequestTrait::updateHostFromUri",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\RequestTrait::withUri",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\RequestTrait::getUri",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\RequestTrait::withMethod",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\RequestTrait::getMethod",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\RequestTrait::withRequestTarget",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\RequestTrait::getRequestTarget",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\MessageTrait::validateAndTrimHeader",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\MessageTrait::setHeaders",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\MessageTrait::withBody",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\MessageTrait::getBody",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\MessageTrait::withoutHeader",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\MessageTrait::withAddedHeader",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\MessageTrait::withHeader",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\MessageTrait::getHeaderLine",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\MessageTrait::getHeader",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\MessageTrait::hasHeader",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\MessageTrait::getHeaders",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\MessageTrait::withProtocolVersion",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\MessageTrait::getProtocolVersion",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Uri::rawurlencodeMatchZero",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Uri::filterQueryAndFragment",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Uri::filterPath",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Uri::filterPort",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Uri::isNonStandardPort",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Uri::createUriString",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Uri::withFragment",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Uri::withQuery",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Uri::withPath",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Uri::withPort",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Uri::withHost",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Uri::withUserInfo",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Uri::withScheme",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Uri::getFragment",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Uri::getQuery",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Uri::getPath",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Uri::getPort",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Uri::getHost",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Uri::getUserInfo",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Uri::getAuthority",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Uri::getScheme",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Uri::__toString",
        requests,
    ),
    (
        "WordPress\\AiClientDependencies\\Nyholm\\Psr7\\Uri::__construct",
        requests,
    ),
    ("IXR_Message::tag_close", requests),
    ("IXR_Message::cdata", requests),
    ("IXR_Message::tag_open", requests),
    ("IXR_Message::parse", requests),
    ("IXR_Message::IXR_Message", requests),
    ("IXR_Message::__construct", requests),
    ("IXR_Request::getXml", requests),
    ("IXR_Request::getLength", requests),
    ("IXR_Request::IXR_Request", requests),
    ("IXR_Request::__construct", requests),
    ("IXR_Date::getTimestamp", requests),
    ("IXR_Date::getXml", requests),
    ("IXR_Date::getIso", requests),
    ("IXR_Date::parseIso", requests),
    ("IXR_Date::parseTimestamp", requests),
    ("IXR_Date::IXR_Date", requests),
    ("IXR_Date::__construct", requests),
    ("IXR_Error::getXml", requests),
    ("IXR_Error::IXR_Error", requests),
    ("IXR_Error::__construct", requests),
    ("IXR_Base64::getXml", requests),
    ("IXR_Base64::IXR_Base64", requests),
    ("IXR_Base64::__construct", requests),
    ("IXR_Value::isStruct", requests),
    ("IXR_Value::getXml", requests),
    ("IXR_Value::calculateType", requests),
    ("IXR_Value::IXR_Value", requests),
    ("IXR_Value::__construct", requests),
    ("SimplePie\\Restriction::get_value", requests),
    ("SimplePie\\Restriction::get_type", requests),
    ("SimplePie\\Restriction::get_relationship", requests),
    ("SimplePie\\Restriction::__toString", requests),
    ("SimplePie\\Restriction::__construct", requests),
    ("SimplePie\\Rating::get_value", requests),
    ("SimplePie\\Rating::get_scheme", requests),
    ("SimplePie\\Rating::__toString", requests),
    ("SimplePie\\Rating::__construct", requests),
    ("SimplePie\\Copyright::get_attribution", requests),
    ("SimplePie\\Copyright::get_url", requests),
    ("SimplePie\\Copyright::__toString", requests),
    ("SimplePie\\Copyright::__construct", requests),
    ("SimplePie\\Credit::get_name", requests),
    ("SimplePie\\Credit::get_scheme", requests),
    ("SimplePie\\Credit::get_role", requests),
    ("SimplePie\\Credit::__toString", requests),
    ("SimplePie\\Credit::__construct", requests),
    ("SimplePie\\Caption::get_type", requests),
    ("SimplePie\\Caption::get_text", requests),
    ("SimplePie\\Caption::get_starttime", requests),
    ("SimplePie\\Caption::get_language", requests),
    ("SimplePie\\Caption::get_endtime", requests),
    ("SimplePie\\Caption::__toString", requests),
    ("SimplePie\\Caption::__construct", requests),
    ("SimplePie\\Category::get_type", requests),
    ("SimplePie\\Category::get_label", requests),
    ("SimplePie\\Category::get_scheme", requests),
    ("SimplePie\\Category::get_term", requests),
    ("SimplePie\\Category::__toString", requests),
    ("SimplePie\\Category::__construct", requests),
    ("SimplePie\\Author::get_email", requests),
    ("SimplePie\\Author::get_link", requests),
    ("SimplePie\\Author::get_name", requests),
    ("SimplePie\\Author::__toString", requests),
    ("SimplePie\\Author::__construct", requests),
    ("SimplePie\\Misc::encoding", requests),
    ("SimplePie\\Misc::url_remove_credentials", requests),
    ("SimplePie\\Misc::is_isegment_nz_nc", requests),
    ("SimplePie\\Misc::atom_10_content_construct_type", requests),
    ("SimplePie\\Misc::element_implode", requests),
    ("SimplePie\\Misc::array_merge_recursive", requests),
    ("SimplePie\\Misc::fix_protocol", requests),
    ("SimplePie\\Misc::normalize_url", requests),
    ("SimplePie\\Misc::compress_parse_url", requests),
    ("SimplePie\\Misc::parse_url", requests),
    ("SimplePie\\Misc::absolutize_url", requests),
    ("SimplePie\\Content\\Type\\Sniffer::unknown", requests),
    (
        "SimplePie\\Content\\Type\\Sniffer::text_or_binary",
        requests,
    ),
    ("SimplePie\\Content\\Type\\Sniffer::image", requests),
    ("SimplePie\\Content\\Type\\Sniffer::get_type", requests),
    ("SimplePie\\Content\\Type\\Sniffer::feed_or_html", requests),
    ("SimplePie\\Content\\Type\\Sniffer::__construct", requests),
    ("SimplePie\\Gzdecode::parse", requests),
    ("SimplePie\\Gzdecode::__set", requests),
    ("SimplePie\\Gzdecode::__construct", requests),
    ("SimplePie\\HTTP\\Parser::value_char", requests),
    ("SimplePie\\HTTP\\Parser::value", requests),
    ("SimplePie\\HTTP\\Parser::status", requests),
    ("SimplePie\\HTTP\\Parser::replace_header", requests),
    ("SimplePie\\HTTP\\Parser::reason", requests),
    ("SimplePie\\HTTP\\Parser::quote_escaped", requests),
    ("SimplePie\\HTTP\\Parser::quote_char", requests),
    ("SimplePie\\HTTP\\Parser::quote", requests),
    ("SimplePie\\HTTP\\Parser::prepareHeaders", requests),
    ("SimplePie\\HTTP\\Parser::parse", requests),
    ("SimplePie\\HTTP\\Parser::new_line", requests),
    ("SimplePie\\HTTP\\Parser::name", requests),
    ("SimplePie\\HTTP\\Parser::linear_whitespace", requests),
    ("SimplePie\\HTTP\\Parser::is_linear_whitespace", requests),
    ("SimplePie\\HTTP\\Parser::http_version", requests),
    ("SimplePie\\HTTP\\Parser::has_data", requests),
    ("SimplePie\\HTTP\\Parser::chunked", requests),
    ("SimplePie\\HTTP\\Parser::body", requests),
    ("SimplePie\\HTTP\\Parser::add_header", requests),
    ("SimplePie\\HTTP\\Parser::__construct", requests),
    (
        "SimplePie\\XML\\Declaration\\Parser::version_value",
        requests,
    ),
    (
        "SimplePie\\XML\\Declaration\\Parser::version_name",
        requests,
    ),
    (
        "SimplePie\\XML\\Declaration\\Parser::version_equals",
        requests,
    ),
    (
        "SimplePie\\XML\\Declaration\\Parser::standalone_value",
        requests,
    ),
    (
        "SimplePie\\XML\\Declaration\\Parser::standalone_name",
        requests,
    ),
    (
        "SimplePie\\XML\\Declaration\\Parser::standalone_equals",
        requests,
    ),
    (
        "SimplePie\\XML\\Declaration\\Parser::skip_whitespace",
        requests,
    ),
    ("SimplePie\\XML\\Declaration\\Parser::parse", requests),
    ("SimplePie\\XML\\Declaration\\Parser::has_data", requests),
    ("SimplePie\\XML\\Declaration\\Parser::get_value", requests),
    (
        "SimplePie\\XML\\Declaration\\Parser::encoding_value",
        requests,
    ),
    (
        "SimplePie\\XML\\Declaration\\Parser::encoding_name",
        requests,
    ),
    (
        "SimplePie\\XML\\Declaration\\Parser::encoding_equals",
        requests,
    ),
    (
        "SimplePie\\XML\\Declaration\\Parser::before_version_name",
        requests,
    ),
    ("SimplePie\\XML\\Declaration\\Parser::__construct", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::DKIM_BodyC", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::DKIM_HeaderC", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::DKIM_QP", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::addrAppend", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::addrFormat", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::encodeHeader", requests),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::base64EncodeWrapMB",
        requests,
    ),
    ("PHPMailer\\PHPMailer\\PHPMailer::wrapText", requests),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::utf8CharBoundary",
        requests,
    ),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::hasLineLongerThanMax",
        requests,
    ),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::stripTrailingBreaks",
        requests,
    ),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::stripTrailingWSP",
        requests,
    ),
    ("PHPMailer\\PHPMailer\\PHPMailer::hasMultiBytes", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::encodeString", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::encodeQ", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::encodeQP", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::textLine", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::headerLine", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::has8bitChars", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::secureHeader", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::filenameToType", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::_mime_types", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::mb_pathinfo", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::isShellSafe", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::isPermittedPath", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::quotedString", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::getLE", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::createBody", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::generateId", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::setBoundaries", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::rfcDate", requests),
    ("PHPMailer\\PHPMailer\\POP3::setError", requests),
    ("PHPMailer\\PHPMailer\\POP3::getErrors", requests),
    ("PHPMailer\\PHPMailer\\POP3::checkResponse", requests),
    ("PHPMailer\\PHPMailer\\POP3::catchWarning", requests),
    ("PHPMailer\\PHPMailer\\POP3::stripControls", requests),
    ("PHPMailer\\PHPMailer\\DSNConfigurator::mailer", requests),
    ("PHPMailer\\PHPMailer\\DSNConfigurator::configure", requests),
    ("PHPMailer\\PHPMailer\\DSNConfigurator::parseDSN", requests),
    (
        "PHPMailer\\PHPMailer\\DSNConfigurator::applyConfig",
        requests,
    ),
    (
        "PHPMailer\\PHPMailer\\DSNConfigurator::configureSMTP",
        requests,
    ),
    (
        "PHPMailer\\PHPMailer\\DSNConfigurator::configureOptions",
        requests,
    ),
    ("PHPMailer\\PHPMailer\\DSNConfigurator::parseUrl", requests),
    ("PHPMailer\\PHPMailer\\Exception::errorMessage", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::isHTML", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::isSMTP", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::isMail", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::isSendmail", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::isQmail", requests),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::parseSendmailPath",
        requests,
    ),
    ("PHPMailer\\PHPMailer\\PHPMailer::addAddress", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::addCC", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::addBCC", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::addReplyTo", requests),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::addOrEnqueueAnAddress",
        requests,
    ),
    ("PHPMailer\\PHPMailer\\PHPMailer::addAnAddress", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::setFrom", requests),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::getLastMessageID",
        requests,
    ),
    ("PHPMailer\\PHPMailer\\PHPMailer::validateAddress", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::idnSupported", requests),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::punyencodeAddress",
        requests,
    ),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::addressHasUnicodeLocalPart",
        requests,
    ),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::anyAddressHasUnicodeLocalPart",
        requests,
    ),
    ("PHPMailer\\PHPMailer\\PHPMailer::needsSMTPUTF8", requests),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::clearQueuedAddresses",
        requests,
    ),
    ("PHPMailer\\PHPMailer\\PHPMailer::clearAddresses", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::clearCCs", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::clearBCCs", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::clearReplyTos", requests),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::clearAllRecipients",
        requests,
    ),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::clearAttachments",
        requests,
    ),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::clearCustomHeaders",
        requests,
    ),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::clearCustomHeader",
        requests,
    ),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::replaceCustomHeader",
        requests,
    ),
    ("PHPMailer\\PHPMailer\\PHPMailer::addCustomHeader", requests),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::getCustomHeaders",
        requests,
    ),
    ("PHPMailer\\PHPMailer\\PHPMailer::getToAddresses", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::getCcAddresses", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::getBccAddresses", requests),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::getReplyToAddresses",
        requests,
    ),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::getAllRecipientAddresses",
        requests,
    ),
    ("PHPMailer\\PHPMailer\\PHPMailer::setError", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::isError", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::lang", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::setLanguage", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::getTranslations", requests),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::validateEncoding",
        requests,
    ),
    ("PHPMailer\\PHPMailer\\PHPMailer::cidExists", requests),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::inlineImageExists",
        requests,
    ),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::attachmentExists",
        requests,
    ),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::alternativeExists",
        requests,
    ),
    ("PHPMailer\\PHPMailer\\PHPMailer::setMessageType", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::getBoundary", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::endBoundary", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::set", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::setWordWrap", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::getAttachments", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::addAttachment", requests),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::addStringAttachment",
        requests,
    ),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::addEmbeddedImage",
        requests,
    ),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::addStringEmbeddedImage",
        requests,
    ),
    ("PHPMailer\\PHPMailer\\PHPMailer::__construct", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::setLE", requests),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::fileIsAccessible",
        requests,
    ),
    ("PHPMailer\\PHPMailer\\PHPMailer::isValidHost", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::serverHostname", requests),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::setSMTPXclientAttribute",
        requests,
    ),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::getSMTPXclientAttributes",
        requests,
    ),
    ("PHPMailer\\PHPMailer\\PHPMailer::sign", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::getBoundaries", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::getMailMIME", requests),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::getSentMIMEMessage",
        requests,
    ),
    ("PHPMailer\\PHPMailer\\PHPMailer::encodeFile", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::attachAll", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::sanitiseDate", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::createHeader", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::decodeHeader", requests),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::parseEmailString",
        requests,
    ),
    (
        "PHPMailer\\PHPMailer\\PHPMailer::parseSimplerAddresses",
        requests,
    ),
    ("PHPMailer\\PHPMailer\\PHPMailer::parseAddresses", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::html2text", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::msgHTML", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::getOAuth", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::doCallback", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::edebug", requests),
    ("PHPMailer\\PHPMailer\\PHPMailer::normalizeBreaks", requests),
    ("getid3_lib::LittleEndian2Float", requests),
    ("getid3_quicktime::QuicktimeLanguageLookup", requests),
    ("getid3_quicktime::QuicktimeVideoCodecLookup", requests),
    ("getid3_quicktime::QuicktimeAudioCodecLookup", requests),
    ("getid3_quicktime::QuicktimeDCOMLookup", requests),
    ("getid3_quicktime::QuicktimeColorNameLookup", requests),
    ("getid3_quicktime::QuicktimeSTIKLookup", requests),
    ("getid3_quicktime::QuicktimeIODSaudioProfileName", requests),
    ("getid3_quicktime::QuicktimeIODSvideoProfileName", requests),
    ("getid3_quicktime::QuicktimeContentRatingLookup", requests),
    (
        "getid3_quicktime::QuicktimeStoreAccountTypeLookup",
        requests,
    ),
    ("getid3_quicktime::QuicktimeStoreFrontCodeLookup", requests),
    ("AMFStream::__construct", requests),
    ("AMFStream::readByte", requests),
    ("AMFStream::readInt", requests),
    ("AMFStream::readLong", requests),
    ("AMFStream::readDouble", requests),
    ("AMFStream::readUTF", requests),
    ("AMFStream::readLongUTF", requests),
    ("AMFStream::read", requests),
    ("AMFStream::peekByte", requests),
    ("AMFStream::peekInt", requests),
    ("AMFStream::peekLong", requests),
    ("AMFStream::peekDouble", requests),
    ("AMFStream::peekUTF", requests),
    ("AMFStream::peekLongUTF", requests),
    ("AMFReader::__construct", requests),
    ("AMFReader::readData", requests),
    ("AMFReader::readDouble", requests),
    ("AMFReader::readBoolean", requests),
    ("AMFReader::readString", requests),
    ("AMFReader::readObject", requests),
    ("AMFReader::readMixedArray", requests),
    ("AMFReader::readArray", requests),
    ("AMFReader::readDate", requests),
    ("AMFReader::readLongString", requests),
    ("AMFReader::readXML", requests),
    ("AMFReader::readTypedObject", requests),
    ("AVCSequenceParameterSetReader::__construct", requests),
    ("AVCSequenceParameterSetReader::readData", requests),
    ("AVCSequenceParameterSetReader::skipBits", requests),
    ("AVCSequenceParameterSetReader::getBit", requests),
    ("AVCSequenceParameterSetReader::getBits", requests),
    ("AVCSequenceParameterSetReader::expGolombUe", requests),
    ("AVCSequenceParameterSetReader::expGolombSe", requests),
    ("AVCSequenceParameterSetReader::getWidth", requests),
    ("AVCSequenceParameterSetReader::getHeight", requests),
    (
        "getid3_id3v2::LookupExtendedHeaderRestrictionsTagSizeLimits",
        requests,
    ),
    (
        "getid3_id3v2::LookupExtendedHeaderRestrictionsTextEncodings",
        requests,
    ),
    (
        "getid3_id3v2::LookupExtendedHeaderRestrictionsTextFieldSize",
        requests,
    ),
    (
        "getid3_id3v2::LookupExtendedHeaderRestrictionsImageEncoding",
        requests,
    ),
    (
        "getid3_id3v2::LookupExtendedHeaderRestrictionsImageSizeSize",
        requests,
    ),
    ("getid3_id3v2::LookupCurrencyUnits", requests),
    ("getid3_id3v2::LookupCurrencyCountry", requests),
    ("getid3_flac::parseSTREAMINFOdata", requests),
    ("PclZipUtilPathReduction", requests),
    ("PclZipUtilPathInclusion", requests),
    ("PclZipUtilTranslateWinPath", requests),
    ("PclZipUtilOptionText", requests),
    ("PclZip::errorCode", requests),
    ("PclZip::errorName", requests),
    ("PclZip::errorInfo", requests),
    ("PclZip::privErrorLog", requests),
    ("PclZip::privErrorReset", requests),
    ("PclZip::__construct", requests),
    ("PclZip::PclZip", requests),
    ("PclZip::privConvertHeader2FileInfo", requests),
    ("PclZip::privOptionDefaultThreshold", requests),
    ("PclZip::privCalculateStoredFilename", requests),
    ("getID3::GetFileFormatArray", requests),
    ("getID3::GetFileFormat", requests),
    ("getid3_lib::ksort_recursive", requests),
    ("getid3_lib::safe_inc", requests),
    ("getid3_riff::parseWAVEFORMATex", requests),
    ("getid3_riff::ParseBITMAPINFOHEADER", requests),
    ("getid3_riff::ParseDIVXTAG", requests),
    ("getid3_riff::parseComments", requests),
    ("getid3_asf::codecListObjectTypeLookup", requests),
    ("getid3_asf::KnownGUIDs", requests),
    ("getid3_asf::GUIDname", requests),
    ("getid3_asf::ASFIndexObjectIndexTypeLookup", requests),
    ("getid3_asf::GUIDtoBytestring", requests),
    ("getid3_asf::BytestringToGUID", requests),
    ("getid3_asf::FILETIMEtoUNIXtime", requests),
    ("getid3_asf::WMpictureTypeLookup", requests),
    ("getid3_asf::metadataLibraryObjectDataTypeLookup", requests),
    ("getid3_asf::TrimTerm", requests),
    ("getid3_id3v2::LanguageLookup", requests),
    ("getid3_id3v2::ETCOEventLookup", requests),
    ("getid3_id3v2::SYTLContentTypeLookup", requests),
    ("getid3_id3v2::APICPictureTypeLookup", requests),
    ("getid3_id3v2::COMRReceivedAsLookup", requests),
    ("getid3_id3v2::RVA2ChannelTypeLookup", requests),
    ("getid3_id3v2::FrameNameLongLookup", requests),
    ("getid3_id3v2::FrameNameShortLookup", requests),
    ("getid3_id3v2::TextEncodingTerminatorLookup", requests),
    ("getid3_id3v2::TextEncodingNameLookup", requests),
    ("getid3_id3v2::RemoveStringTerminator", requests),
    ("getid3_id3v2::MakeUTF16emptyStringEmpty", requests),
    ("getid3_id3v2::IsValidID3v2FrameName", requests),
    ("getid3_id3v2::IsANumber", requests),
    ("getid3_id3v2::IsValidDateStampString", requests),
    ("getid3_id3v2::ID3v2HeaderLength", requests),
    ("getid3_id3v2::ID3v22iTunesBrokenFrameName", requests),
    ("getid3_mp3::MPEGaudioVersionArray", requests),
    ("getid3_mp3::MPEGaudioLayerArray", requests),
    ("getid3_mp3::MPEGaudioBitrateArray", requests),
    ("getid3_mp3::MPEGaudioFrequencyArray", requests),
    ("getid3_mp3::MPEGaudioChannelModeArray", requests),
    ("getid3_mp3::MPEGaudioModeExtensionArray", requests),
    ("getid3_mp3::MPEGaudioEmphasisArray", requests),
    ("getid3_mp3::MPEGaudioHeaderBytesValid", requests),
    ("getid3_mp3::MPEGaudioHeaderValid", requests),
    ("getid3_mp3::MPEGaudioHeaderDecode", requests),
    ("getid3_mp3::MPEGaudioFrameLength", requests),
    ("getid3_mp3::ClosestStandardMP3Bitrate", requests),
    ("getid3_mp3::XingVBRidOffset", requests),
    ("getid3_mp3::LAMEvbrMethodLookup", requests),
    ("getid3_mp3::LAMEmiscStereoModeLookup", requests),
    ("getid3_mp3::LAMEmiscSourceSampleFrequencyLookup", requests),
    ("getid3_mp3::LAMEsurroundInfoLookup", requests),
    ("getid3_mp3::LAMEpresetUsedLookup", requests),
    ("getid3_matroska::TargetTypeValue", requests),
    ("getid3_matroska::BlockLacingType", requests),
    ("getid3_matroska::CodecIDtoCommonName", requests),
    ("getid3_matroska::displayUnit", requests),
    ("getid3_riff::waveSNDMtagLookup", requests),
    ("getid3_riff::wFormatTagLookup", requests),
    ("getid3_riff::fourccLookup", requests),
    ("getid3_ac3::sampleRateCodeLookup", requests),
    ("getid3_ac3::sampleRateCodeLookup2", requests),
    ("getid3_ac3::serviceTypeLookup", requests),
    ("getid3_ac3::audioCodingModeLookup", requests),
    ("getid3_ac3::centerMixLevelLookup", requests),
    ("getid3_ac3::surroundMixLevelLookup", requests),
    ("getid3_ac3::dolbySurroundModeLookup", requests),
    ("getid3_ac3::channelsEnabledLookup", requests),
    ("getid3_ac3::heavyCompression", requests),
    ("getid3_ac3::roomTypeLookup", requests),
    ("getid3_ac3::frameSizeLookup", requests),
    ("getid3_ac3::bitrateLookup", requests),
    ("getid3_ac3::blocksPerSyncFrame", requests),
    ("getid3_dts::bitrateLookup", requests),
    ("getid3_dts::sampleRateLookup", requests),
    ("getid3_dts::bitPerSampleLookup", requests),
    ("getid3_dts::numChannelsLookup", requests),
    ("getid3_dts::channelArrangementLookup", requests),
    ("getid3_dts::dialogNormalization", requests),
    ("getid3_flac::metaBlockTypeLookup", requests),
    ("getid3_flac::applicationIDLookup", requests),
    ("getid3_flac::pictureTypeLookup", requests),
    ("getid3_ogg::SpeexBandModeLookup", requests),
    ("getid3_ogg::OggPageSegmentLength", requests),
    ("getid3_ogg::get_quality_from_nominal_bitrate", requests),
    ("getid3_ogg::TheoraColorSpace", requests),
    ("getid3_ogg::TheoraPixelFormat", requests),
    ("getid3_flv::audioFormatLookup", requests),
    ("getid3_flv::audioRateLookup", requests),
    ("getid3_flv::audioBitDepthLookup", requests),
    ("getid3_flv::videoCodecLookup", requests),
    ("getid3_id3v1::cutfield", requests),
    ("getid3_id3v1::ArrayOfGenres", requests),
    ("getid3_id3v1::LookupGenreName", requests),
    ("getid3_id3v1::LookupGenreID", requests),
    ("getid3_id3v1::StandardiseID3v1GenreName", requests),
    ("getid3_id3v1::GenerateID3v1Tag", requests),
    ("getid3_lib::array_max", requests),
    ("getid3_lib::array_min", requests),
    ("getid3_lib::array_merge_clobber", requests),
    ("getid3_lib::array_merge_noclobber", requests),
    ("getid3_lib::flipped_array_merge_noclobber", requests),
    ("getid3_lib::CreateDeepArray", requests),
    ("getid3_lib::fileextension", requests),
    ("getid3_lib::mb_basename", requests),
    ("getid3_lib::PrintHexBytes", requests),
    ("getid3_lib::MultiByteCharString2HTML", requests),
    ("getid3_lib::recursiveMultiByteCharString2HTML", requests),
    ("getid3_lib::Float2BinaryDecimal", requests),
    ("getid3_lib::NormalizeBinaryPoint", requests),
    ("getid3_lib::Float2String", requests),
    ("getid3_lib::BigEndian2Float", requests),
    ("getid3_lib::ImageExtFromMime", requests),
    ("getid3_lib::trimNullByte", requests),
    ("getid3_lib::RGADamplitude2dB", requests),
    ("getid3_lib::RGADgainString", requests),
    ("getid3_lib::RGADadjustmentLookup", requests),
    ("getid3_lib::RGADoriginatorLookup", requests),
    ("getid3_lib::RGADnameLookup", requests),
    ("getid3_lib::PlaytimeString", requests),
    ("getid3_lib::DateMac2Unix", requests),
    ("getid3_lib::FixedPoint2_30", requests),
    ("getid3_lib::FixedPoint16_16", requests),
    ("getid3_lib::FixedPoint8_8", requests),
    ("getid3_lib::DecimalBinary2Float", requests),
    ("getid3_lib::DecimalizeFraction", requests),
    ("getid3_lib::SafeDiv", requests),
    ("getid3_lib::LittleEndian2Bin", requests),
    ("getid3_lib::BigEndian2Bin", requests),
    ("getid3_lib::Bin2String", requests),
    ("getid3_lib::Dec2Bin", requests),
    ("getid3_lib::Bin2Dec", requests),
    ("getid3_lib::iconv_fallback_utf16_utf8", requests),
    ("getid3_lib::iconv_fallback_utf16_iso88591", requests),
    ("getid3_lib::iconv_fallback_utf16le_iso88591", requests),
    ("getid3_lib::iconv_fallback_utf16be_iso88591", requests),
    ("getid3_lib::iconv_fallback_utf16le_utf8", requests),
    ("getid3_lib::iconv_fallback_utf16be_utf8", requests),
    ("getid3_lib::iconv_fallback_utf8_utf16", requests),
    ("getid3_lib::iconv_fallback_utf8_utf16le", requests),
    ("getid3_lib::iconv_fallback_utf8_utf16be", requests),
    ("getid3_lib::iconv_fallback_utf8_iso88591", requests),
    ("getid3_lib::iconv_fallback_iso88591_utf16", requests),
    ("getid3_lib::iconv_fallback_iso88591_utf16le", requests),
    ("getid3_lib::iconv_fallback_iso88591_utf16be", requests),
    ("getid3_lib::iconv_fallback_iso88591_utf8", requests),
    ("getid3_lib::iconv_fallback_int_utf8", requests),
    ("getid3_lib::intValueSupported", requests),
    ("getid3_lib::trunc", requests),
    ("getid3_lib::CastAsInt", requests),
    ("getid3_lib::LittleEndian2String", requests),
    ("getid3_lib::BigEndian2String", requests),
    ("getid3_lib::LittleEndian2Int", requests),
    ("getid3_lib::BigEndian2Int", requests),
    ("SimplePie\\IRI::to_uri", requests),
    ("SimplePie\\IRI::set_userinfo", requests),
    ("SimplePie\\IRI::set_scheme", requests),
    ("SimplePie\\IRI::set_query", requests),
    ("SimplePie\\IRI::set_port", requests),
    ("SimplePie\\IRI::set_path", requests),
    ("SimplePie\\IRI::set_iri", requests),
    ("SimplePie\\IRI::set_host", requests),
    ("SimplePie\\IRI::set_fragment", requests),
    ("SimplePie\\IRI::set_authority", requests),
    ("SimplePie\\IRI::scheme_normalization", requests),
    (
        "SimplePie\\IRI::replace_invalid_with_pct_encoding",
        requests,
    ),
    (
        "SimplePie\\IRI::remove_iunreserved_percent_encoded",
        requests,
    ),
    ("SimplePie\\IRI::remove_dot_segments", requests),
    ("SimplePie\\IRI::parse_iri", requests),
    ("SimplePie\\IRI::is_valid", requests),
    ("SimplePie\\IRI::get_uri", requests),
    ("SimplePie\\IRI::get_iri", requests),
    ("SimplePie\\IRI::get_iauthority", requests),
    ("SimplePie\\IRI::get_authority", requests),
    ("SimplePie\\IRI::absolutize", requests),
    ("SimplePie\\IRI::__unset", requests),
    ("SimplePie\\IRI::__isset", requests),
    ("SimplePie\\IRI::__get", requests),
    ("SimplePie\\IRI::__set", requests),
    ("SimplePie\\IRI::__toString", requests),
    ("SimplePie\\IRI::__construct", requests),
    ("SimplePie\\Misc::windows_1252_to_utf8", requests),
    ("SimplePie\\Misc::parse_str", requests),
    ("SimplePie\\Misc::percent_encoding_normalization", requests),
    ("SimplePie\\Misc::parse_mime", requests),
    ("SimplePie\\Misc::atom_10_construct_type", requests),
    ("SimplePie\\Misc::atom_03_construct_type", requests),
    ("SimplePie\\Misc::uncomment_rfc822", requests),
    ("SimplePie\\Misc::time_hms", requests),
    ("SimplePie\\Misc::strip_comments", requests),
    ("SimplePie\\Misc::space_separated_tokens", requests),
    ("SimplePie\\Misc::is_remote_uri", requests),
    ("SimplePie\\Misc::codepoint_to_utf8", requests),
    (
        "WpOrg\\Requests\\Utility\\FilteredIterator::unserialize",
        requests,
    ),
    (
        "WpOrg\\Requests\\Utility\\FilteredIterator::current",
        requests,
    ),
    (
        "WpOrg\\Requests\\Utility\\FilteredIterator::__wakeup",
        requests,
    ),
    (
        "WpOrg\\Requests\\Utility\\FilteredIterator::__unserialize",
        requests,
    ),
    (
        "WpOrg\\Requests\\Utility\\FilteredIterator::__construct",
        requests,
    ),
    (
        "WpOrg\\Requests\\Cookie\\Jar::before_redirect_check",
        requests,
    ),
    (
        "WpOrg\\Requests\\Exception\\InvalidArgument::create",
        requests,
    ),
    (
        "WpOrg\\Requests\\Exception\\ArgumentCount::create",
        requests,
    ),
    (
        "WpOrg\\Requests\\Exception\\Transport\\Curl::getReason",
        requests,
    ),
    (
        "WpOrg\\Requests\\Exception\\Transport\\Curl::__construct",
        requests,
    ),
    (
        "WpOrg\\Requests\\Exception\\Http\\StatusUnknown::__construct",
        requests,
    ),
    (
        "WpOrg\\Requests\\Proxy\\Http::fsockopen_remote_host_path",
        requests,
    ),
    (
        "WpOrg\\Requests\\Proxy\\Http::fsockopen_remote_socket",
        requests,
    ),
    (
        "WpOrg\\Requests\\Iri::replace_invalid_with_pct_encoding",
        requests,
    ),
    (
        "WpOrg\\Requests\\Iri::remove_iunreserved_percent_encoded",
        requests,
    ),
    (
        "WpOrg\\Requests\\Utility\\CaseInsensitiveDictionary::getAll",
        requests,
    ),
    (
        "WpOrg\\Requests\\Utility\\CaseInsensitiveDictionary::getIterator",
        requests,
    ),
    (
        "WpOrg\\Requests\\Utility\\CaseInsensitiveDictionary::offsetUnset",
        requests,
    ),
    (
        "WpOrg\\Requests\\Utility\\CaseInsensitiveDictionary::offsetSet",
        requests,
    ),
    (
        "WpOrg\\Requests\\Utility\\CaseInsensitiveDictionary::offsetGet",
        requests,
    ),
    (
        "WpOrg\\Requests\\Utility\\CaseInsensitiveDictionary::offsetExists",
        requests,
    ),
    (
        "WpOrg\\Requests\\Utility\\CaseInsensitiveDictionary::__construct",
        requests,
    ),
    (
        "WpOrg\\Requests\\Utility\\InputValidator::is_curl_handle",
        requests,
    ),
    (
        "WpOrg\\Requests\\Utility\\InputValidator::is_iterable",
        requests,
    ),
    (
        "WpOrg\\Requests\\Utility\\InputValidator::has_array_access",
        requests,
    ),
    (
        "WpOrg\\Requests\\Utility\\InputValidator::is_stringable_object",
        requests,
    ),
    (
        "WpOrg\\Requests\\Utility\\InputValidator::is_numeric_array_key",
        requests,
    ),
    (
        "WpOrg\\Requests\\Utility\\InputValidator::is_string_or_stringable",
        requests,
    ),
    ("SimplePie\\Net\\IPv6::checkIPv6", requests),
    ("SimplePie\\Net\\IPv6::check_ipv6", requests),
    ("SimplePie\\Net\\IPv6::compress", requests),
    ("SimplePie\\Net\\IPv6::uncompress", requests),
    ("WpOrg\\Requests\\Requests::parse_response", requests),
    ("WpOrg\\Requests\\Requests::compatible_gzinflate", requests),
    ("WpOrg\\Requests\\Requests::decompress", requests),
    ("WpOrg\\Requests\\Requests::decode_chunked", requests),
    ("WpOrg\\Requests\\Requests::flatten", requests),
    ("WpOrg\\Requests\\Session::merge_request", requests),
    ("WpOrg\\Requests\\Session::__wakeup", requests),
    ("WpOrg\\Requests\\Session::__unset", requests),
    ("WpOrg\\Requests\\Session::__isset", requests),
    ("WpOrg\\Requests\\Session::__set", requests),
    ("WpOrg\\Requests\\Session::__get", requests),
    ("WpOrg\\Requests\\Session::__construct", requests),
    ("WpOrg\\Requests\\Cookie\\Jar::before_request", requests),
    ("WpOrg\\Requests\\Cookie\\Jar::register", requests),
    ("WpOrg\\Requests\\Cookie\\Jar::getIterator", requests),
    ("WpOrg\\Requests\\Cookie\\Jar::offsetUnset", requests),
    ("WpOrg\\Requests\\Cookie\\Jar::offsetSet", requests),
    ("WpOrg\\Requests\\Cookie\\Jar::offsetGet", requests),
    ("WpOrg\\Requests\\Cookie\\Jar::offsetExists", requests),
    ("WpOrg\\Requests\\Cookie\\Jar::normalize_cookie", requests),
    ("WpOrg\\Requests\\Cookie\\Jar::__construct", requests),
    ("WpOrg\\Requests\\Cookie::parse_from_headers", requests),
    ("WpOrg\\Requests\\Cookie::parse", requests),
    ("WpOrg\\Requests\\Cookie::format_for_set_cookie", requests),
    ("WpOrg\\Requests\\Cookie::format_for_header", requests),
    ("WpOrg\\Requests\\Cookie::normalize_attribute", requests),
    ("WpOrg\\Requests\\Cookie::normalize", requests),
    ("WpOrg\\Requests\\Cookie::path_matches", requests),
    ("WpOrg\\Requests\\Cookie::domain_matches", requests),
    ("WpOrg\\Requests\\Cookie::uri_matches", requests),
    ("WpOrg\\Requests\\Cookie::is_expired", requests),
    ("WpOrg\\Requests\\Cookie::__toString", requests),
    ("WpOrg\\Requests\\Cookie::__construct", requests),
    ("WpOrg\\Requests\\Response::decode_body", requests),
    ("WpOrg\\Requests\\Response::throw_for_status", requests),
    ("WpOrg\\Requests\\Response::is_redirect", requests),
    ("WpOrg\\Requests\\Response::__construct", requests),
    ("WpOrg\\Requests\\Exception\\Http::get_class", requests),
    ("WpOrg\\Requests\\Exception\\Http::getReason", requests),
    ("WpOrg\\Requests\\Exception\\Http::__construct", requests),
    ("WpOrg\\Requests\\Exception::getType", requests),
    ("WpOrg\\Requests\\Exception::getData", requests),
    ("WpOrg\\Requests\\Exception::__construct", requests),
    ("WpOrg\\Requests\\Proxy\\Http::get_auth_string", requests),
    ("WpOrg\\Requests\\Proxy\\Http::fsockopen_header", requests),
    ("WpOrg\\Requests\\Proxy\\Http::register", requests),
    ("WpOrg\\Requests\\Proxy\\Http::__construct", requests),
    ("WpOrg\\Requests\\Auth\\Basic::getAuthString", requests),
    ("WpOrg\\Requests\\Auth\\Basic::fsockopen_header", requests),
    ("WpOrg\\Requests\\Auth\\Basic::register", requests),
    ("WpOrg\\Requests\\Auth\\Basic::__construct", requests),
    ("WpOrg\\Requests\\Hooks::__wakeup", requests),
    ("WpOrg\\Requests\\Hooks::dispatch", requests),
    ("WpOrg\\Requests\\Hooks::register", requests),
    ("WpOrg\\Requests\\IdnaEncoder::adapt", requests),
    ("WpOrg\\Requests\\IdnaEncoder::digit_to_char", requests),
    ("WpOrg\\Requests\\IdnaEncoder::punycode_encode", requests),
    ("WpOrg\\Requests\\IdnaEncoder::utf8_to_codepoints", requests),
    ("WpOrg\\Requests\\IdnaEncoder::nameprep", requests),
    ("WpOrg\\Requests\\IdnaEncoder::is_ascii", requests),
    ("WpOrg\\Requests\\IdnaEncoder::to_ascii", requests),
    ("WpOrg\\Requests\\IdnaEncoder::encode", requests),
    ("WpOrg\\Requests\\Iri::to_uri", requests),
    ("WpOrg\\Requests\\Iri::set_userinfo", requests),
    ("WpOrg\\Requests\\Iri::set_scheme", requests),
    ("WpOrg\\Requests\\Iri::set_query", requests),
    ("WpOrg\\Requests\\Iri::set_port", requests),
    ("WpOrg\\Requests\\Iri::set_path", requests),
    ("WpOrg\\Requests\\Iri::set_iri", requests),
    ("WpOrg\\Requests\\Iri::set_host", requests),
    ("WpOrg\\Requests\\Iri::set_fragment", requests),
    ("WpOrg\\Requests\\Iri::set_authority", requests),
    ("WpOrg\\Requests\\Iri::scheme_normalization", requests),
    ("WpOrg\\Requests\\Iri::remove_dot_segments", requests),
    ("WpOrg\\Requests\\Iri::parse_iri", requests),
    ("WpOrg\\Requests\\Iri::is_valid", requests),
    ("WpOrg\\Requests\\Iri::get_uri", requests),
    ("WpOrg\\Requests\\Iri::get_iri", requests),
    ("WpOrg\\Requests\\Iri::get_iauthority", requests),
    ("WpOrg\\Requests\\Iri::get_authority", requests),
    ("WpOrg\\Requests\\Iri::absolutize", requests),
    ("WpOrg\\Requests\\Iri::__wakeup", requests),
    ("WpOrg\\Requests\\Iri::__unset", requests),
    ("WpOrg\\Requests\\Iri::__isset", requests),
    ("WpOrg\\Requests\\Iri::__get", requests),
    ("WpOrg\\Requests\\Iri::__set", requests),
    ("WpOrg\\Requests\\Iri::__toString", requests),
    ("WpOrg\\Requests\\Iri::__construct", requests),
    ("WpOrg\\Requests\\Response\\Headers::getIterator", requests),
    ("WpOrg\\Requests\\Response\\Headers::flatten", requests),
    ("WpOrg\\Requests\\Response\\Headers::getValues", requests),
    ("WpOrg\\Requests\\Response\\Headers::offsetSet", requests),
    ("WpOrg\\Requests\\Response\\Headers::offsetGet", requests),
    ("WpOrg\\Requests\\Port::get", requests),
    ("WpOrg\\Requests\\Ssl::verify_certificate", requests),
    ("WpOrg\\Requests\\Ssl::match_domain", requests),
    ("WpOrg\\Requests\\Ssl::verify_reference_name", requests),
    ("WpOrg\\Requests\\Ipv6::uncompress", requests),
    ("WpOrg\\Requests\\Ipv6::compress", requests),
    ("WpOrg\\Requests\\Ipv6::check_ipv6", requests),
    ("wp_check_widget_editor_deps", comment_api),
    ("wp_strip_inline_note_markers", comment_api),
    ("wp_create_initial_comment_meta", comment_api),
    // REST schema helpers (wp-includes/rest-api.php).
    ("rest_is_array", rest_schema),
    ("rest_is_object", rest_schema),
    ("rest_is_ip_address", rest_schema),
    ("rest_parse_hex_color", rest_schema),
    ("rest_are_values_equal", rest_schema),
    ("rest_stabilize_value", rest_schema),
    ("rest_get_best_type_for_value", rest_schema),
    ("rest_sanitize_array", rest_schema),
    ("rest_sanitize_object", rest_schema),
    ("rest_validate_array_contains_unique_items", rest_schema),
    ("rest_get_allowed_schema_keywords", rest_schema),
    ("rest_default_additional_properties_to_false", rest_schema),
    ("rest_validate_json_schema_pattern", rest_schema),
    ("rest_find_matching_pattern_property_schema", rest_schema),
    ("rest_get_url_prefix", rest_schema),
    ("rest_validate_null_value_from_schema", rest_schema),
    ("rest_validate_boolean_value_from_schema", rest_schema),
    ("rest_validate_value_from_schema", rest_schema),
    ("rest_sanitize_value_from_schema", rest_schema),
    ("rest_validate_enum", rest_schema),
    ("rest_validate_string_value_from_schema", rest_schema),
    ("rest_validate_integer_value_from_schema", rest_schema),
    ("rest_validate_number_value_from_schema", rest_schema),
    ("rest_validate_array_value_from_schema", rest_schema),
    ("rest_validate_object_value_from_schema", rest_schema),
    ("rest_handle_multi_type_schema", rest_schema),
    ("rest_find_any_matching_schema", rest_schema),
    ("rest_find_one_matching_schema", rest_schema),
    ("rest_is_field_included", rest_schema),
    ("rest_get_avatar_sizes", rest_schema),
    ("rest_get_endpoint_args_for_schema", rest_schema),
    ("rest_convert_error_to_response", rest_schema),
    ("rest_ensure_request", rest_schema),
    ("rest_filter_response_by_context", rest_schema),
    ("register_rest_field", rest_schema),
    ("rest_cookie_collect_status", rest_schema),
    ("rest_application_password_collect_status", rest_schema),
    ("rest_application_password_check_errors", rest_schema),
    ("rest_get_authenticated_app_password", rest_schema),
    ("WP_REST_Server::__construct", rest_schema),
    ("WP_REST_Server::register_route", rest_schema),
    ("WP_REST_Server::get_routes", rest_schema),
    ("WP_REST_Server::get_namespaces", rest_schema),
    ("WP_REST_Server::get_route_options", rest_schema),
    ("WP_REST_Server::is_dispatching", rest_schema),
    ("WP_REST_Server::get_json_encode_options", rest_schema),
    ("WP_REST_Server::get_headers", rest_schema),
    ("WP_REST_Server::get_data_for_route", rest_schema),
    ("WP_REST_Server::get_data_for_routes", rest_schema),
    ("WP_Comment::__construct", rest_schema),
    ("WP_Comment::to_array", rest_schema),
    ("WP_Comment::add_child", rest_schema),
    ("WP_Comment::get_child", rest_schema),
    ("WP_Comment::get_children", rest_schema),
    ("WP_Comment::populated_children", rest_schema),
    ("WP_Widget::__construct", rest_schema),
    ("WP_Widget::WP_Widget", rest_schema),
    ("WP_Widget::get_field_name", rest_schema),
    ("WP_Widget::get_field_id", rest_schema),
    ("WP_Widget::_register", rest_schema),
    ("WP_Widget::_set", rest_schema),
    ("WP_Widget::_get_display_callback", rest_schema),
    ("WP_Widget::_get_update_callback", rest_schema),
    ("WP_Widget::_get_form_callback", rest_schema),
    ("WP_Widget::is_preview", rest_schema),
    ("WP_Widget::display_callback", rest_schema),
    ("WP_Widget::update_callback", rest_schema),
    ("WP_Widget::form_callback", rest_schema),
    ("WP_Widget::_register_one", rest_schema),
    ("WP_Widget::save_settings", rest_schema),
    ("WP_Widget::get_settings", rest_schema),
    ("WP_Widget::update", rest_schema),
    ("WP_Widget::form", rest_schema),
    ("WP_Widget_Factory::__construct", rest_schema),
    ("WP_Widget_Factory::WP_Widget_Factory", rest_schema),
    ("WP_Widget_Factory::register", rest_schema),
    ("WP_Widget_Factory::unregister", rest_schema),
    ("WP_Widget_Factory::_register_widgets", rest_schema),
    ("WP_Widget_Factory::get_widget_object", rest_schema),
    ("WP_Widget_Factory::get_widget_key", rest_schema),
    ("register_widget", rest_schema),
    ("unregister_widget", rest_schema),
    ("the_widget", rest_schema),
    ("dynamic_sidebar", rest_schema),
    ("register_rest_route", rest_schema),
    ("rest_handle_options_request", rest_schema),
    ("wp_is_rest_endpoint", rest_schema),
    ("WP_REST_Server::check_authentication", rest_schema),
    ("WP_Comment_Query::__construct", rest_schema),
    ("WP_Comment_Query::parse_query", rest_schema),
    ("WP_Comment_Query::parse_order", rest_schema),
    ("WP_Comment_Query::__call", rest_schema),
    ("WP_Nav_Menu_Widget::__construct", rest_schema),
    ("WP_Widget_Archives::__construct", rest_schema),
    ("WP_Widget_Block::__construct", rest_schema),
    ("WP_Widget_Calendar::__construct", rest_schema),
    ("WP_Widget_Categories::__construct", rest_schema),
    ("WP_Widget_Custom_HTML::__construct", rest_schema),
    ("WP_Widget_Links::__construct", rest_schema),
    ("WP_Widget_Meta::__construct", rest_schema),
    ("WP_Widget_Pages::__construct", rest_schema),
    ("WP_Widget_Recent_Comments::__construct", rest_schema),
    ("WP_Widget_Recent_Posts::__construct", rest_schema),
    ("WP_Widget_RSS::__construct", rest_schema),
    ("WP_Widget_Search::__construct", rest_schema),
    ("WP_Widget_Tag_Cloud::__construct", rest_schema),
    ("WP_Widget_Text::__construct", rest_schema),
    ("WP_Customize_Widgets::get_setting_id", rest_schema),
    ("WP_Customize_Widgets::parse_widget_id", rest_schema),
    ("WP_Customize_Widgets::parse_widget_setting_id", rest_schema),
    ("WP_Customize_Widgets::get_setting_type", rest_schema),
    ("WP_Customize_Widgets::is_wide_widget", rest_schema),
    (
        "WP_Customize_Widgets::sanitize_sidebar_widgets",
        rest_schema,
    ),
    (
        "WP_Customize_Widgets::sanitize_sidebar_widgets_js_instance",
        rest_schema,
    ),
    ("WP_Customize_Widgets::tally_rendered_widgets", rest_schema),
    ("WP_Customize_Widgets::is_widget_rendered", rest_schema),
    ("WP_Customize_Widgets::is_sidebar_rendered", rest_schema),
    (
        "WP_Customize_Widgets::tally_sidebars_via_is_active_sidebar_calls",
        rest_schema,
    ),
    (
        "WP_Customize_Widgets::tally_sidebars_via_dynamic_sidebar_calls",
        rest_schema,
    ),
    (
        "WP_Customize_Widgets::get_selective_refreshable_widgets",
        rest_schema,
    ),
    (
        "WP_Customize_Widgets::is_widget_selective_refreshable",
        rest_schema,
    ),
    ("WP_Customize_Widgets::get_setting_args", rest_schema),
    ("WP_Customize_Widgets::start_dynamic_sidebar", rest_schema),
    ("WP_Customize_Widgets::end_dynamic_sidebar", rest_schema),
    (
        "WP_Customize_Widgets::filter_dynamic_sidebar_params",
        rest_schema,
    ),
    (
        "WP_Customize_Widgets::filter_wp_kses_allowed_data_attributes",
        rest_schema,
    ),
    (
        "WP_Customize_Widgets::filter_sidebars_widgets_for_rendering_widget",
        rest_schema,
    ),
    (
        "WP_Customize_Widgets::is_option_capture_ignored",
        rest_schema,
    ),
    ("WP_Customize_Widgets::get_captured_options", rest_schema),
    ("WP_Customize_Widgets::get_captured_option", rest_schema),
    ("WP_Customize_Widgets::count_captured_options", rest_schema),
    (
        "WP_Customize_Widgets::start_capturing_option_updates",
        rest_schema,
    ),
    (
        "WP_Customize_Widgets::stop_capturing_option_updates",
        rest_schema,
    ),
    (
        "WP_Customize_Widgets::capture_filter_pre_update_option",
        rest_schema,
    ),
    (
        "WP_Customize_Widgets::capture_filter_pre_get_option",
        rest_schema,
    ),
    (
        "WP_Customize_Manager::_sanitize_header_textcolor",
        rest_schema,
    ),
    (
        "WP_Customize_Manager::_sanitize_background_setting",
        rest_schema,
    ),
    (
        "WP_Customize_Manager::_validate_external_header_video",
        rest_schema,
    ),
    (
        "WP_Customize_Manager::_sanitize_external_header_video",
        rest_schema,
    ),
    ("WP_Customize_Manager::_cmp_priority", rest_schema),
    ("WP_Customize_Manager::customize_preview_html5", rest_schema),
    ("WP_Customize_Manager::customize_preview_base", rest_schema),
    (
        "WP_Customize_Manager::customize_preview_signature",
        rest_schema,
    ),
    (
        "WP_Customize_Manager::remove_preview_signature",
        rest_schema,
    ),
    ("WP_Customize_Manager::wp_redirect_status", rest_schema),
    ("WP_Customize_Manager::set_autofocus", rest_schema),
    ("WP_Customize_Manager::settings_previewed", rest_schema),
    ("WP_Customize_Manager::doing_ajax", rest_schema),
    ("WP_Widget_RSS::form", rest_schema),
    ("WP_Widget_RSS::update", rest_schema),
    ("WP_REST_Request::from_url", rest_schema),
    ("WP_HTTP_Response::__construct", rest_schema),
    ("WP_HTTP_Response::get_data", rest_schema),
    ("WP_HTTP_Response::get_headers", rest_schema),
    ("WP_HTTP_Response::get_status", rest_schema),
    ("WP_HTTP_Response::header", rest_schema),
    ("WP_HTTP_Response::jsonSerialize", rest_schema),
    ("WP_HTTP_Response::set_data", rest_schema),
    ("WP_HTTP_Response::set_headers", rest_schema),
    ("WP_HTTP_Response::set_status", rest_schema),
    ("WP_REST_Response::add_link", rest_schema),
    ("WP_REST_Response::add_links", rest_schema),
    ("WP_REST_Response::as_error", rest_schema),
    ("WP_REST_Response::get_curies", rest_schema),
    ("WP_REST_Response::get_links", rest_schema),
    ("WP_REST_Response::get_matched_handler", rest_schema),
    ("WP_REST_Response::get_matched_route", rest_schema),
    ("WP_REST_Response::is_error", rest_schema),
    ("WP_REST_Response::link_header", rest_schema),
    ("WP_REST_Response::remove_link", rest_schema),
    ("WP_REST_Response::set_matched_handler", rest_schema),
    ("WP_REST_Response::set_matched_route", rest_schema),
    ("rest_get_route_for_post_type_items", rest_schema),
    ("rest_get_route_for_taxonomy_items", rest_schema),
    ("rest_get_route_for_post", rest_schema),
    ("rest_get_route_for_term", rest_schema),
    // Sidebar registry (wp-includes/widgets.php).
    ("register_sidebar", widgets_api),
    ("register_sidebars", widgets_api),
    ("unregister_sidebar", widgets_api),
    ("is_registered_sidebar", widgets_api),
    ("wp_get_widget_defaults", widgets_api),
    ("_get_widget_id_base", widgets_api),
    ("wp_parse_widget_id", widgets_api),
    ("wp_widget_description", widgets_api),
    ("wp_register_sidebar_widget", widgets_api),
    ("wp_unregister_sidebar_widget", widgets_api),
    ("wp_register_widget_control", widgets_api),
    ("wp_unregister_widget_control", widgets_api),
    ("_register_widget_update_callback", widgets_api),
    ("_register_widget_form_callback", widgets_api),
    ("wp_get_sidebars_widgets", widgets_api),
    ("wp_set_sidebars_widgets", widgets_api),
    ("wp_assign_widget_to_sidebar", widgets_api),
    ("is_dynamic_sidebar", widgets_api),
    ("is_active_sidebar", widgets_api),
    ("is_active_widget", widgets_api),
    ("wp_convert_widget_settings", widgets_api),
    ("wp_sidebar_description", widgets_api),
    ("wp_widget_rss_process", widgets_api),
    ("wp_widget_rss_form", widgets_api),
    ("_wp_remove_unregistered_widgets", widgets_api),
    ("wp_get_sidebar", widgets_api),
    ("wp_map_sidebars_widgets", widgets_api),
    ("wp_use_widgets_block_editor", widgets_api),
    ("WP_REST_Request::__construct", rest_schema),
    ("WP_REST_Request::add_header", rest_schema),
    ("WP_REST_Request::canonicalize_header_name", rest_schema),
    ("WP_REST_Request::get_attributes", rest_schema),
    ("WP_REST_Request::get_body", rest_schema),
    ("WP_REST_Request::get_body_params", rest_schema),
    ("WP_REST_Request::get_content_type", rest_schema),
    ("WP_REST_Request::get_default_params", rest_schema),
    ("WP_REST_Request::get_file_params", rest_schema),
    ("WP_REST_Request::get_header", rest_schema),
    ("WP_REST_Request::get_header_as_array", rest_schema),
    ("WP_REST_Request::get_headers", rest_schema),
    ("WP_REST_Request::get_json_params", rest_schema),
    ("WP_REST_Request::get_method", rest_schema),
    ("WP_REST_Request::get_param", rest_schema),
    ("WP_REST_Request::get_parameter_order", rest_schema),
    ("WP_REST_Request::get_params", rest_schema),
    ("WP_REST_Request::get_query_params", rest_schema),
    ("WP_REST_Request::get_route", rest_schema),
    ("WP_REST_Request::get_url_params", rest_schema),
    ("WP_REST_Request::has_param", rest_schema),
    ("WP_REST_Request::has_valid_params", rest_schema),
    ("WP_REST_Request::is_json_content_type", rest_schema),
    ("WP_REST_Request::is_method", rest_schema),
    ("WP_REST_Request::offsetExists", rest_schema),
    ("WP_REST_Request::offsetGet", rest_schema),
    ("WP_REST_Request::offsetSet", rest_schema),
    ("WP_REST_Request::offsetUnset", rest_schema),
    ("WP_REST_Request::parse_body_params", rest_schema),
    ("WP_REST_Request::parse_json_params", rest_schema),
    ("WP_REST_Request::remove_header", rest_schema),
    ("WP_REST_Request::sanitize_params", rest_schema),
    ("WP_REST_Request::set_attributes", rest_schema),
    ("WP_REST_Request::set_body", rest_schema),
    ("WP_REST_Request::set_body_params", rest_schema),
    ("WP_REST_Request::set_default_params", rest_schema),
    ("WP_REST_Request::set_file_params", rest_schema),
    ("WP_REST_Request::set_header", rest_schema),
    ("WP_REST_Request::set_headers", rest_schema),
    ("WP_REST_Request::set_method", rest_schema),
    ("WP_REST_Request::set_param", rest_schema),
    ("WP_REST_Request::set_query_params", rest_schema),
    ("WP_REST_Request::set_route", rest_schema),
    ("WP_REST_Request::set_url_params", rest_schema),
    (
        "wp_maybe_disable_outgoing_pings_for_environment",
        comment_api,
    ),
    ("transients", |_, input| {
        Ok(crate::transient_vectors::replay(input)?)
    }),
    ("autoload", |_, input| {
        Ok(crate::autoload_vectors::replay(input)?)
    }),
    ("sanitize-option", |_, input| {
        Ok(crate::sanitize_option_vectors::replay(input)?)
    }),
    // URLs and KSES.
    ("wp_allowed_protocols", url),
    ("esc_url", url),
    ("sanitize_url", url),
    ("esc_url_raw", url),
    ("wp_parse_url", url),
    ("_deep_replace", url),
    ("wp_kses_no_null", url),
    ("wp_kses_decode_entities", url),
    ("wp_kses_bad_protocol", url),
    ("wp_kses_bad_protocol_once", url),
    ("wp_kses_bad_protocol_once2", url),
    ("wp_kses_hair", url),
    ("wp_kses_hair_parse", url),
    ("wp_kses_attr_parse", url),
    ("wp_kses_one_attr", url),
    ("wp_kses_uri_attributes", url),
    ("wp_kses_data", url),
    // Escaping.
    ("wp_strip_all_tags", escaping),
    ("wp_pre_kses_less_than", escaping),
    ("_sanitize_text_fields", escaping),
    // HTTP client.
    ("wp_http_validate_url", http_client),
    ("WP_Http::is_ip_address", http_client),
    ("wp_remote_request", http_client),
    ("wp_remote_fopen", http_client),
    ("wp_remote_retrieve_cookie", http_client),
    ("wp_remote_retrieve_cookie_value", http_client),
    ("WP_oEmbed::get_provider", http_client),
    ("wp_oembed_add_provider", http_client),
    ("wp_oembed_remove_provider", http_client),
    ("WP_oEmbed::get_data", http_client),
    ("WP_oEmbed::get_html", http_client),
    ("wp_oembed_get", http_client),
    ("wp_oembed_ensure_format", http_client),
    ("WP_HTTP_Proxy", http_client),
    ("sanitize_text_field", escaping),
    ("sanitize_textarea_field", escaping),
    ("_wp_specialchars", escaping),
    ("_canonical_charset", escaping),
    ("esc_html", escaping),
    ("esc_attr", escaping),
    // Entities, UTF-8 and email.
    ("wp_kses_normalize_entities", entities),
    ("valid_unicode", entities),
    ("wp_check_invalid_utf8", |_, input| {
        Ok(crate::sanitize_option_vectors::replay_utf8_request(input)?)
    }),
    ("wp_is_valid_utf8", utf8),
    ("wp_scrub_utf8", utf8),
    ("_is_utf8_charset", utf8),
    ("sanitize_email", email),
    ("is_email", email),
    // Database and PHP values.
    ("db_determine_charset", db_determine_charset),
    ("db_sql_modes", db_sql_modes),
    ("stored_value", |_, input| {
        let bytes = wprs_php::encode_stored(&wprs_php::Value::from_json(input))?;
        Ok(json!(String::from_utf8(bytes)?))
    }),
    ("absint", absint),
    ("wp_validate_boolean", |_, input| {
        Ok(json!(wprs_php::wp_validate_boolean(
            &wprs_php::Value::from_json(input)
        )))
    }),
    // WXR parsing and PHP serialization reader (SPEC §5.3, §6.19).
    ("php-unserialize", php_unserialize_vector),
    ("wxr-parse", wxr_parse_vector),
    // Block registries, bindings, editor context, parser parts and block type classes.
    ("WP_Block_Styles_Registry::register", block_registries),
    (
        "WP_Block_Pattern_Categories_Registry::register",
        block_registries,
    ),
    ("WP_Block_Patterns_Registry::register", block_registries),
    ("WP_Block_Bindings_Registry::register", block_registries),
    ("WP_Block_Editor_Context::__construct", block_registries),
    ("WP_Block_Parser::freeform", block_registries),
    ("WP_Block_Type_Registry::register", block_registries),
    // WP_Theme block patterns.
    ("WP_Theme::get_block_patterns", theme_patterns),
    ("WP_Theme::cache_add", theme_patterns),
    // Block render helpers.
    (
        "get_border_color_classes_for_block_core_search",
        block_helpers,
    ),
    ("get_color_classes_for_block_core_search", block_helpers),
    (
        "get_typography_classes_for_block_core_search",
        block_helpers,
    ),
    ("apply_block_core_search_border_styles", block_helpers),
    ("block_core_social_link_get_color_classes", block_helpers),
    ("block_core_social_link_get_color_styles", block_helpers),
    ("block_core_social_link_services", block_helpers),
    ("block_core_home_link_build_css_colors", block_helpers),
    ("block_core_navigation_link_build_css_colors", block_helpers),
    ("block_core_gallery_get_column_gap_value", block_helpers),
    (
        "block_core_gallery_data_id_backcompatibility",
        block_helpers,
    ),
    ("block_core_page_list_get_submenu_visibility", block_helpers),
    ("block_core_page_list_nest_pages", block_helpers),
    ("block_core_latest_posts_migrate_categories", block_helpers),
    ("block_core_latest_posts_get_excerpt_length", block_helpers),
    ("block_core_navigation_link_maybe_urldecode", block_helpers),
    (
        "block_core_navigation_submenu_get_submenu_visibility",
        block_helpers,
    ),
    (
        "block_core_shared_navigation_render_submenu_icon",
        block_helpers,
    ),
    ("wp_latest_comments_draft_or_post_title", block_helpers),
    (
        "block_core_post_template_uses_featured_image",
        block_helpers,
    ),
    ("block_core_navigation_get_post_ids", block_helpers),
    ("block_core_post_time_to_read_word_count", block_helpers),
    ("block_core_heading_render", block_helpers),
    ("block_core_tabs_generate_tabs_list", block_helpers),
    ("block_core_tabs_provide_context", block_helpers),
    ("block_core_tab_panel_render", block_helpers),
    (
        "WP_Interactivity_API_Directives_Processor::next_balanced_tag_closer_tag",
        interactivity_directives,
    ),
    (
        "WP_Interactivity_API::process_directives",
        interactivity_api,
    ),
    ("WP_Interactivity_API::state", interactivity_api),
    (
        "block_core_navigation_parse_blocks_from_menu_items",
        block_helpers,
    ),
    ("get_template_hierarchy", block_template_helpers),
    ("wp_is_theme_directory_ignored", block_template_helpers),
    ("_flatten_blocks", block_template_helpers),
    (
        "_inject_theme_attribute_in_template_part_block",
        block_template_helpers,
    ),
    (
        "_remove_theme_attribute_from_template_part_block",
        block_template_helpers,
    ),
    ("_filter_block_template_part_area", block_template_helpers),
    ("wp_embed_defaults", embed_helpers),
    ("WP_Embed::get_embed_handler_html", embed_helpers),
    ("wp_map_nav_menu_locations", nav_menu_registry),
    ("WP_Widget_Media::__construct", media_widget_helpers),
    (
        "WP_Widget_Media::render_control_template_scripts",
        media_widget_templates,
    ),
    ("print_embed_sharing_button", embed_template),
    ("_search_terms_tidy", deprecated_pure),
    ("wp_register_alignment_support", block_supports_helpers),
    ("wp_normalize_state_preset_vars", block_states_editor),
    ("styles_for_block_core_search", core_block_helpers),
    // TinyMCE scripts.
    ("wp_register_tinymce_scripts", tinymce),
    ("wp_register_development_scripts", tinymce),
    ("wp_tinymce_inline_scripts", tinymce),
    ("_WP_Editors::wp_fullscreen_html", tinymce),
    ("_WP_Editors::print_default_editor_scripts", tinymce),
    // functions.wp-scripts.php & functions.wp-styles.php.
    ("wp_register_script", scripts_functions),
    ("wp_print_scripts", scripts_functions),
    ("wp_register_style", scripts_functions),
    ("wp_print_styles", scripts_functions),
    // wp-includes/template.php.
    ("get_query_template", template),
    ("locate_template", template),
    ("wp_finalize_template_enhancement_output_buffer", template),
    // wp-includes/author-template.php & get_header/footer/sidebar.
    ("get_the_author", author_template),
    ("wp_list_authors", author_template),
    ("get_header", author_template),
    // _WP_Editors helpers.
    ("_WP_Editors::get_translation", editor),
    ("_WP_Editors::wp_mce_translation", editor),
    ("_WP_Editors::parse_settings", editor),
    ("_WP_Editors::_parse_init", editor),
    ("_WP_Editors::default_settings", editor),
    ("_WP_Editors::get_mce_locale", editor),
    ("_WP_Editors::get_baseurl", editor),
    // WP_Scripts wrappers.
    ("WP_Scripts::print_inline_script", scripts_wrappers),
    ("WP_Scripts::print_scripts_l10n", scripts_wrappers),
    (
        "WP_Dependencies::get_dependency_warning_message",
        scripts_wrappers,
    ),
    // Checklist walkers.
    ("WP_Screen::in_admin", crate::screen_vectors::evaluate),
    ("WP_Screen::get_option", crate::screen_vectors::evaluate),
    ("WP_Screen::add_help_tab", crate::screen_vectors::evaluate),
    (
        "WP_Screen::render_screen_reader_content",
        crate::screen_vectors::evaluate,
    ),
    ("add_menu_page", crate::plugin_api_vectors::evaluate),
    ("get_admin_page_parent", crate::plugin_api_vectors::evaluate),
    ("add_allowed_options", crate::plugin_api_vectors::evaluate),
    ("get_plugin_data", crate::plugin_api_vectors::evaluate),
    ("add_meta_box", crate::template_misc_vectors::evaluate),
    (
        "add_settings_section",
        crate::template_misc_vectors::evaluate,
    ),
    ("get_submit_button", crate::template_misc_vectors::evaluate),
    (
        "extract_from_markers",
        crate::template_misc_vectors::evaluate,
    ),
    (
        "wp_make_theme_file_tree",
        crate::template_misc_vectors::evaluate,
    ),
    (
        "WP_List_Table::__construct",
        crate::list_table_vectors::evaluate,
    ),
    (
        "WP_List_Table::get_views_links",
        crate::list_table_vectors::evaluate,
    ),
    (
        "WP_List_Table::get_column_info",
        crate::list_table_vectors::evaluate,
    ),
    (
        "WP_List_Table::print_column_headers",
        crate::list_table_vectors::evaluate,
    ),
    (
        "WP_List_Table::single_row_columns",
        crate::list_table_vectors::evaluate,
    ),
    (
        "WP_REST_Controller::register_routes",
        crate::rest_core_vectors::evaluate,
    ),
    (
        "WP_REST_Controller::get_item_schema",
        crate::rest_core_vectors::evaluate,
    ),
    (
        "WP_REST_Controller::add_additional_fields_schema",
        crate::rest_core_vectors::evaluate,
    ),
    (
        "WP_REST_Server::send_header",
        crate::rest_core_vectors::evaluate,
    ),
    (
        "WP_REST_Server::envelope_response",
        crate::rest_core_vectors::evaluate,
    ),
    (
        "rest_handle_deprecated_function",
        crate::rest_core_vectors::evaluate,
    ),
    (
        "WP_REST_Meta_Fields::get_field_schema",
        crate::rest_meta_fields_vectors::evaluate,
    ),
    (
        "WP_REST_Meta_Fields::prepare_value",
        crate::rest_meta_fields_vectors::evaluate,
    ),
    (
        "WP_REST_Meta_Fields::update_value",
        crate::rest_meta_fields_vectors::evaluate,
    ),
    (
        "WP_REST_Search_Handler::search_items",
        crate::rest_search_sidebars_vectors::evaluate,
    ),
    (
        "WP_REST_Search_Controller::get_item_schema",
        crate::rest_search_sidebars_vectors::evaluate,
    ),
    (
        "WP_REST_Sidebars_Controller::get_items",
        crate::rest_search_sidebars_vectors::evaluate,
    ),
    (
        "WP_REST_Widgets_Controller::create_item",
        crate::rest_widgets_vectors::evaluate,
    ),
    (
        "WP_REST_Widget_Types_Controller::encode_form_data",
        crate::rest_widgets_vectors::evaluate,
    ),
    (
        "WP_REST_View_Config_Controller::get_items",
        crate::rest_endpoints_batch_vectors::evaluate,
    ),
    (
        "WP_REST_URL_Details_Controller::parse_url_details",
        crate::rest_endpoints_batch_vectors::evaluate,
    ),
    (
        "WP_REST_Block_Patterns_Controller::get_items",
        crate::rest_endpoints_batch_vectors::evaluate,
    ),
    (
        "WP_REST_Block_Pattern_Categories_Controller::get_item_schema",
        crate::rest_endpoints_batch_vectors::evaluate,
    ),
    (
        "WP_REST_Navigation_Fallback_Controller::get_item",
        crate::rest_endpoints_batch_vectors::evaluate,
    ),
    (
        "WP_REST_Abilities_V1_Run_Controller::execute_ability",
        crate::rest_endpoints_batch2_vectors::evaluate,
    ),
    (
        "WP_REST_Abilities_V1_List_Controller::get_items",
        crate::rest_endpoints_batch2_vectors::evaluate,
    ),
    (
        "WP_REST_Font_Collections_Controller::get_items",
        crate::rest_endpoints_batch2_vectors::evaluate,
    ),
    (
        "WP_REST_Icon_Collections_Controller::get_items",
        crate::rest_endpoints_batch2_vectors::evaluate,
    ),
    (
        "WP_REST_Icons_Controller::get_icon",
        crate::rest_endpoints_batch2_vectors::evaluate,
    ),
    (
        "WP_Screen::render_screen_options",
        crate::screen_post_vectors::evaluate,
    ),
    (
        "_wp_get_allowed_postdata",
        crate::screen_post_vectors::evaluate,
    ),
    ("_wp_admin_html_begin", crate::screen_post_vectors::evaluate),
    (
        "get_column_headers",
        crate::dashboard_screen_vectors::evaluate,
    ),
    ("_get_list_table", crate::dashboard_screen_vectors::evaluate),
    (
        "wp_print_community_events_markup",
        crate::dashboard_screen_vectors::evaluate,
    ),
    (
        "wp_dashboard_browser_nag",
        crate::dashboard_screen_vectors::evaluate,
    ),
    (
        "WP_Application_Passwords_List_Table::get_columns",
        crate::list_table_subclasses_vectors::evaluate,
    ),
    (
        "WP_Themes_List_Table::__construct",
        crate::list_table_subclasses_vectors::evaluate,
    ),
    (
        "WP_Post_Comments_List_Table::get_column_info",
        crate::list_table_subclasses_vectors::evaluate,
    ),
    (
        "WP_Upgrader_Skin::__construct",
        crate::upgrader_skins_vectors::evaluate,
    ),
    (
        "Automatic_Upgrader_Skin::feedback",
        crate::upgrader_skins_vectors::evaluate,
    ),
    (
        "Language_Pack_Upgrader_Skin::__construct",
        crate::upgrader_skins_vectors::evaluate,
    ),
    (
        "Bulk_Upgrader_Skin::__construct",
        crate::upgrader_skins_extra_vectors::evaluate,
    ),
    (
        "File_Upload_Upgrader::__construct",
        crate::upgrader_skins_extra_vectors::evaluate,
    ),
    (
        "Plugin_Installer_Skin::__construct",
        crate::upgrader_skins_extra_vectors::evaluate,
    ),
    (
        "Theme_Installer_Skin::__construct",
        crate::upgrader_skins_extra_vectors::evaluate,
    ),
    (
        "WP_Posts_List_Table::__construct",
        crate::posts_list_table_vectors::evaluate,
    ),
    (
        "WP_Posts_List_Table::extra_tablenav",
        crate::posts_list_table_vectors::evaluate,
    ),
    (
        "WP_Posts_List_Table::column_title",
        crate::posts_list_table_vectors::evaluate,
    ),
    ("Walker_Category_Checklist::start_el", checklist_walkers),
    ("Walker_Nav_Menu_Checklist::start_el", checklist_walkers),
    ("Walker_Nav_Menu_Edit::start_lvl", checklist_walkers),
    ("WP_Theme::_name_sort_i18n", checklist_walkers),
    // Font Library.
    ("WP_Font_Utils::maybe_add_quotes", fonts),
    ("WP_Font_Utils::sanitize_font_family", fonts),
    ("WP_Font_Utils::get_font_face_slug", fonts),
    ("WP_Font_Utils::sanitize_from_schema", fonts),
    ("WP_Font_Utils::get_allowed_font_mime_types", fonts),
    ("WP_Font_Face::generate_and_print", fonts),
    ("WP_Font_Collection::__construct", fonts),
    ("WP_Font_Library::register_font_collection", fonts),
    ("WP_Font_Face_Resolver::parse_settings", fonts),
    // Walkers, emoji helpers and link-template helpers.
    ("Walker::start_el", page_walkers),
    ("Walker_Page::start_el", page_walkers),
    ("Walker_PageDropdown::start_el", page_walkers),
    ("wp_enqueue_emoji_styles", page_walkers),
    ("print_emoji_detection_script", page_walkers),
    ("get_theme_file_path", page_walkers),
    ("get_parent_theme_file_path", page_walkers),
    ("edit_bookmark_link", page_walkers),
    ("get_the_comments_navigation", page_walkers),
    ("get_the_comments_pagination", page_walkers),
    // Block metadata, supports, block list, WP_Block, remaining HTML API, and Walker_Nav_Menu.
    (
        "WP_Block_Metadata_Registry::register_collection",
        block_objects,
    ),
    ("WP_Block_Supports::apply_block_supports", block_objects),
    ("WP_Block_List::__construct", block_objects),
    ("WP_Block::__construct", block_objects),
    ("WP_HTML_Attribute_Token::__construct", block_objects),
    ("Walker_Nav_Menu::start_el", block_objects),
];

/// Run the vectors command: one JSON value per stdin line in, one per line out.
pub fn run(function: &str) -> Result<()> {
    use std::io::{BufRead, Write};
    let replay = VECTORS
        .iter()
        .find(|(name, _)| *name == function)
        .map(|(_, replay)| *replay);
    let mut output = std::io::BufWriter::new(std::io::stdout().lock());
    for line in std::io::stdin().lock().lines() {
        let input: Json = serde_json::from_str(&line?)?;
        let Some(replay) = replay else {
            return Err(format!("Function {function} is not implemented").into());
        };
        let value = replay(function, input)?;
        let mut encoder = serde_json::Serializer::new(&mut output);
        serde::Serialize::serialize(&value, serde_stacker::Serializer::new(&mut encoder))?;
        writeln!(output)?;
    }
    output.flush()?;
    Ok(())
}

fn merged_theme(input: Json) -> Result<Json> {
    Ok(wprs_theme::theme_json::resolve(input)?["merged"].clone())
}

fn theme_css_front(_: &str, input: Json) -> Result<Json> {
    Ok(
        match wprs_theme::theme_json::resolve(input).and_then(|data| {
            Ok(json!({
                "base": wprs_theme::stylesheet::global_base(&data["merged"])?,
                "blocks": wprs_theme::stylesheet::block_node_styles(&data["merged"])?,
            }))
        }) {
            Ok(value) => value,
            Err(error) => json!({"error": error.to_string()}),
        },
    )
}

fn theme_css_styles(_: &str, input: Json) -> Result<Json> {
    Ok(
        match wprs_theme::theme_json::resolve(input)
            .and_then(|data| wprs_theme::stylesheet::styles(&data["merged"]))
        {
            Ok(css) => json!(css),
            Err(error) => json!({"error": error.to_string()}),
        },
    )
}

fn theme_pattern(_: &str, input: Json) -> Result<Json> {
    let slug = input.as_str().ok_or("theme-pattern needs a slug string")?;
    Ok(json!(wprs_theme::patterns::get(slug)?))
}

fn texturize(function: &str, input: Json) -> Result<Json> {
    Ok(crate::texturize_vectors::replay(function, input)?)
}

fn shortcodes(function: &str, input: Json) -> Result<Json> {
    Ok(crate::shortcodes_vectors::replay(function, input)?)
}

fn deprecated(function: &str, input: Json) -> Result<Json> {
    Ok(crate::deprecated_vectors::replay(function, input)?)
}

fn functions_php(function: &str, input: Json) -> Result<Json> {
    Ok(crate::functions_php_vectors::replay(function, input)?)
}

fn option_api(function: &str, input: Json) -> Result<Json> {
    Ok(crate::option_api_vectors::replay(function, &input)?)
}

fn meta_api(function: &str, input: Json) -> Result<Json> {
    Ok(crate::meta_api_vectors::replay(function, &input)?)
}

fn post_api(function: &str, input: Json) -> Result<Json> {
    Ok(crate::post_api_vectors::replay(function, &input)?)
}

fn widgets_api(function: &str, input: Json) -> Result<Json> {
    Ok(crate::widgets_api_vectors::replay(function, &input)?)
}

fn rest_schema(function: &str, input: Json) -> Result<Json> {
    Ok(crate::rest_schema_vectors::replay(function, &input)?)
}

fn requests(function: &str, input: Json) -> Result<Json> {
    Ok(crate::requests_vectors::replay(function, &input)?)
}

fn block_registries(function: &str, input: Json) -> Result<Json> {
    crate::block_registries_vectors::evaluate(function, &input)
}

fn theme_patterns(function: &str, input: Json) -> Result<Json> {
    crate::theme_patterns_vectors::evaluate(function, &input)
}

fn block_helpers(function: &str, input: Json) -> Result<Json> {
    crate::block_helpers_vectors::evaluate(function, &input)
}

fn interactivity_directives(function: &str, input: Json) -> Result<Json> {
    crate::interactivity_directives_vectors::evaluate(function, &input)
}

fn interactivity_api(function: &str, input: Json) -> Result<Json> {
    crate::interactivity_api_vectors::evaluate(function, &input)
}

fn block_template_helpers(function: &str, input: Json) -> Result<Json> {
    crate::block_template_helpers_vectors::evaluate(function, &input)
}

fn embed_helpers(function: &str, input: Json) -> Result<Json> {
    crate::embed_helpers_vectors::evaluate(function, &input)
}

fn deprecated_pure(function: &str, input: Json) -> Result<Json> {
    crate::deprecated_pure_vectors::evaluate(function, &input)
}

fn block_supports_helpers(function: &str, input: Json) -> Result<Json> {
    crate::block_supports_helpers_vectors::evaluate(function, &input)
}

fn block_states_editor(function: &str, input: Json) -> Result<Json> {
    crate::block_states_editor_vectors::evaluate(function, &input)
}

fn core_block_helpers(function: &str, input: Json) -> Result<Json> {
    crate::core_block_helpers_vectors::evaluate(function, &input)
}

fn embed_template(function: &str, input: Json) -> Result<Json> {
    crate::embed_template_vectors::evaluate(function, &input)
}

fn media_widget_templates(function: &str, input: Json) -> Result<Json> {
    crate::media_widget_templates_vectors::evaluate(function, &input)
}

fn media_widget_helpers(function: &str, input: Json) -> Result<Json> {
    crate::media_widget_helpers_vectors::evaluate(function, &input)
}

fn nav_menu_registry(function: &str, input: Json) -> Result<Json> {
    crate::nav_menu_registry_vectors::evaluate(function, &input)
}

fn tinymce(function: &str, input: Json) -> Result<Json> {
    crate::tinymce_vectors::evaluate(function, &input)
}

fn scripts_functions(function: &str, input: Json) -> Result<Json> {
    crate::scripts_functions_vectors::evaluate(function, &input)
}

fn template(function: &str, input: Json) -> Result<Json> {
    crate::template_vectors::evaluate(function, &input)
}

fn author_template(function: &str, input: Json) -> Result<Json> {
    crate::author_template_vectors::evaluate(function, &input)
}

fn editor(function: &str, input: Json) -> Result<Json> {
    crate::editor_vectors::evaluate(function, &input)
}

fn scripts_wrappers(function: &str, input: Json) -> Result<Json> {
    crate::scripts_wrappers_vectors::evaluate(function, &input)
}

fn checklist_walkers(function: &str, input: Json) -> Result<Json> {
    crate::checklist_walkers_vectors::evaluate(function, &input)
}

fn fonts(function: &str, input: Json) -> Result<Json> {
    crate::fonts_vectors::evaluate(function, &input)
}

fn page_walkers(function: &str, input: Json) -> Result<Json> {
    crate::page_walkers_vectors::evaluate(function, &input)
}

fn block_objects(function: &str, input: Json) -> Result<Json> {
    crate::block_objects_vectors::evaluate(function, &input)
}

fn sodium(function: &str, input: Json) -> Result<Json> {
    Ok(crate::sodium_vectors::replay(function, &input)?)
}

fn comment_api(function: &str, input: Json) -> Result<Json> {
    Ok(crate::comment_api_vectors::replay(function, &input)?)
}

fn post_type_api(function: &str, input: Json) -> Result<Json> {
    Ok(crate::post_type_vectors::replay(function, &input)?)
}

fn wpdb_api(function: &str, input: Json) -> Result<Json> {
    Ok(crate::wpdb_api_vectors::replay(function, &input)?)
}

fn wpdb_query(function: &str, input: Json) -> Result<Json> {
    Ok(crate::wpdb_query_vectors::replay(function, &input)?)
}

fn user_rewrite_api(function: &str, input: Json) -> Result<Json> {
    Ok(crate::user_rewrite_vectors::replay(function, &input)?)
}

fn taxonomy_api(function: &str, input: Json) -> Result<Json> {
    Ok(crate::taxonomy_api_vectors::replay(function, &input)?)
}

fn strings(function: &str, input: Json) -> Result<Json> {
    Ok(crate::strings_vectors::replay(function, input)?)
}

fn url(function: &str, input: Json) -> Result<Json> {
    if function == "WP_Http::make_absolute_url" && input.get("relative").is_some() {
        return http_client(function, input);
    }
    Ok(crate::url_vectors::replay(function, input)?)
}

fn escaping(function: &str, input: Json) -> Result<Json> {
    Ok(crate::escaping_vectors::replay(function, input)?)
}

fn entities(function: &str, input: Json) -> Result<Json> {
    Ok(crate::sanitize_option_vectors::replay_entities(
        function, input,
    )?)
}

fn utf8(function: &str, input: Json) -> Result<Json> {
    Ok(crate::sanitize_option_vectors::replay_utf8(
        function, input,
    )?)
}

fn email(function: &str, input: Json) -> Result<Json> {
    Ok(crate::sanitize_option_vectors::replay_email(
        function, input,
    )?)
}

fn db_determine_charset(_: &str, input: Json) -> Result<Json> {
    let wprs_php::Value::Array(array) = &wprs_php::Value::from_json(input) else {
        return Err("Database charset vector must be an array".into());
    };
    let strings = array
        .iter()
        .map(|(_, value)| match value {
            wprs_php::Value::String(bytes) => {
                std::str::from_utf8(bytes).map_err(|_| "Invalid UTF-8 in charset vector")
            }
            _ => Err("Charset vector values must be strings"),
        })
        .collect::<std::result::Result<Vec<_>, _>>()?;
    if strings.len() != 2 {
        return Err("Database charset vector needs charset/collate".into());
    }
    let (charset, collate) = wprs_db::determine_charset(strings[0], strings[1]);
    Ok(json!({"charset":charset, "collate":collate}))
}

fn db_sql_modes(_: &str, input: Json) -> Result<Json> {
    let wprs_php::Value::String(bytes) = &wprs_php::Value::from_json(input) else {
        return Err("SQL mode vector must be a string".into());
    };
    let mut modes = wprs_db::compatible_sql_modes(std::str::from_utf8(bytes)?);
    modes.sort();
    Ok(json!(modes))
}

fn absint(_: &str, input: Json) -> Result<Json> {
    Ok(match wprs_php::absint(&wprs_php::Value::from_json(input)) {
        wprs_php::Value::Int(value) => json!(value),
        wprs_php::Value::Float(value) => json!(value),
        _ => unreachable!("absint returns an int or float"),
    })
}

fn php_unserialize_vector(_: &str, input: Json) -> Result<Json> {
    let raw = input
        .as_str()
        .ok_or("php-unserialize vector expects a string")?;
    let bytes = raw.as_bytes();
    let is_ser_strict = wprs_php::is_serialized(bytes, true);
    let is_ser_loose = wprs_php::is_serialized(bytes, false);
    match wprs_php::php_unserialize(bytes) {
        Ok(val) => {
            let stored = wprs_php::encode_stored(&val)
                .ok()
                .and_then(|b| String::from_utf8(b).ok());
            Ok(json!({
                "ok": true,
                "is_serialized_strict": is_ser_strict,
                "is_serialized_loose": is_ser_loose,
                "value": crate::php_json(&val),
                "stored": stored,
            }))
        }
        Err(err) => Ok(json!({
            "ok": false,
            "is_serialized_strict": is_ser_strict,
            "is_serialized_loose": is_ser_loose,
            "error": err.to_string(),
        })),
    }
}

fn wxr_parse_vector(_: &str, input: Json) -> Result<Json> {
    let bytes = if let Some(path) = input.get("path").and_then(Json::as_str) {
        std::fs::read(path)?
    } else if let Some(xml) = input.get("xml").and_then(Json::as_str) {
        xml.as_bytes().to_vec()
    } else {
        return Err("wxr-parse vector expects {\"path\": ...} or {\"xml\": ...}".into());
    };
    match crate::wxr::parser::parse_wxr(&bytes) {
        Ok(doc) => Ok(json!({
            "ok": true,
            "data": serde_json::to_value(doc)?,
        })),
        Err(err) => Ok(json!({
            "ok": false,
            "code": err.code(),
        })),
    }
}

fn theme_remove_insecure_properties(_: &str, input: Json) -> Result<Json> {
    let doc = input["doc"].clone();
    let origin = input["origin"].as_str().unwrap_or("custom");
    let edit_css = input["edit_css"].as_bool().unwrap_or(false);
    let theme = &wprs_theme::bundled::TWENTY_TWENTY_FIVE;
    let partials = wprs_theme::theme_json::partials(theme);
    let global_settings = &wprs_theme::theme_json::theme_merged(theme)["settings"];
    let sanitized = wprs_theme::stylesheet::remove_insecure_properties(
        doc,
        origin,
        &partials,
        global_settings,
        edit_css,
    )?;
    Ok(crate::php_json(&wprs_php::Value::from_json(sanitized)))
}

fn theme_global_helpers(_: &str, input: Json) -> Result<Json> {
    let op = input["op"].as_str().unwrap_or("");
    let theme = &wprs_theme::bundled::TWENTY_TWENTY_FIVE;
    let partials = wprs_theme::theme_json::partials(theme);
    let out: Json = match op {
        "wp_get_global_settings" => {
            let path: Vec<&str> = input["path"]
                .as_array()
                .map(|a| a.iter().filter_map(Json::as_str).collect())
                .unwrap_or_default();
            let block_name = input["context"]["block_name"].as_str();
            let merged = wprs_theme::theme_json::theme_merged(theme);
            wprs_theme::global_styles::get_global_settings_from_data(merged, &path, block_name)
        }
        "wp_get_global_styles" => {
            let path: Vec<&str> = input["path"]
                .as_array()
                .map(|a| a.iter().filter_map(Json::as_str).collect())
                .unwrap_or_default();
            let block_name = input["context"]["block_name"].as_str();
            let resolve_vars = input["context"]["transforms"]
                .as_array()
                .is_some_and(|a| a.iter().any(|v| v == "resolve-variables"));
            let merged = wprs_theme::theme_json::theme_merged(theme);
            wprs_theme::global_styles::get_global_styles_from_data(
                merged,
                &path,
                block_name,
                resolve_vars,
            )?
        }
        "resolve_variables" => {
            let origin = input["origin"].as_str().unwrap_or("theme");
            let norm = wprs_theme::theme_json::normalize_for_origin(
                input["doc"].clone(),
                origin,
                &partials,
            )?;
            wprs_theme::stylesheet::resolve_variables(&norm)?
        }
        "wp_get_block_css_selector" => {
            let block_type = if let Some(name) = input["block_name"].as_str() {
                let meta = wprs_blocks::registry::metadata(name)
                    .cloned()
                    .unwrap_or(Json::Null);
                json!({
                    "name": name,
                    "selectors": meta.get("selectors").cloned().unwrap_or(Json::Null),
                    "supports": meta.get("supports").cloned().unwrap_or(Json::Null),
                })
            } else {
                input["block_type"].clone()
            };
            let target = &input["target"];
            let fallback = input["fallback"].as_bool().unwrap_or(false);
            match wprs_theme::stylesheet::get_block_css_selector(&block_type, target, fallback) {
                Some(s) => Json::String(s),
                None => Json::Null,
            }
        }
        "wp_theme_has_theme_json" => Json::Bool(true),
        "wp_get_theme_data_custom_templates" => {
            let raw = wprs_theme::theme_json::theme_raw_data(theme)?;
            wprs_theme::theme_json::get_custom_templates(&raw)
        }
        "wp_get_theme_data_template_parts" => {
            let raw = wprs_theme::theme_json::theme_raw_data(theme)?;
            wprs_theme::theme_json::get_template_parts(&raw)
        }
        "wp_get_theme_directory_pattern_slugs" => {
            let raw = wprs_theme::theme_json::theme_raw_data(theme)?;
            wprs_theme::theme_json::get_patterns(&raw)
        }
        "get_settings" => {
            let origin = input["origin"].as_str().unwrap_or("theme");
            let norm = wprs_theme::theme_json::normalize_for_origin(
                input["doc"].clone(),
                origin,
                &partials,
            )?;
            wprs_theme::theme_json::get_settings(&norm)
        }
        "get_raw_data" => {
            let origin = input["origin"].as_str().unwrap_or("theme");
            let norm = wprs_theme::theme_json::normalize_for_origin(
                input["doc"].clone(),
                origin,
                &partials,
            )?;
            wprs_theme::theme_json::get_raw_data(&norm)
        }
        "get_data" => {
            let origin = input["origin"].as_str().unwrap_or("theme");
            let norm = wprs_theme::theme_json::normalize_for_origin(
                input["doc"].clone(),
                origin,
                &partials,
            )?;
            wprs_theme::theme_json::get_data(&norm)
        }
        "get_custom_css" => {
            let origin = input["origin"].as_str().unwrap_or("theme");
            let norm = wprs_theme::theme_json::normalize_for_origin(
                input["doc"].clone(),
                origin,
                &partials,
            )?;
            Json::String(wprs_theme::stylesheet::get_custom_css(&norm)?)
        }
        "get_custom_templates" => {
            let norm = wprs_theme::theme_json::normalize_for_origin(
                input["doc"].clone(),
                "theme",
                &partials,
            )?;
            wprs_theme::theme_json::get_custom_templates(&norm)
        }
        "get_template_parts" => {
            let norm = wprs_theme::theme_json::normalize_for_origin(
                input["doc"].clone(),
                "theme",
                &partials,
            )?;
            wprs_theme::theme_json::get_template_parts(&norm)
        }
        "get_patterns" => {
            let norm = wprs_theme::theme_json::normalize_for_origin(
                input["doc"].clone(),
                "theme",
                &partials,
            )?;
            wprs_theme::theme_json::get_patterns(&norm)
        }
        "get_element_class_name" => Json::String(wprs_theme::stylesheet::get_element_class_name(
            input["element"].as_str().unwrap_or(""),
        )),
        "get_from_editor_settings" => {
            wprs_theme::theme_json::get_from_editor_settings(&input["settings"])
        }
        other => return Err(format!("unknown theme-global-helpers op: {other}").into()),
    };
    Ok(crate::php_json(&wprs_php::Value::from_json(out)))
}

#[derive(Default)]
struct StyleEngineHookCtx {
    hooks: wprs_hooks::Hooks<Self>,
    protocols: wprs_formatting::protocols::ProtocolState,
}

impl wprs_hooks::HookContext for StyleEngineHookCtx {
    fn hooks(&mut self) -> &mut wprs_hooks::Hooks<Self> {
        &mut self.hooks
    }
}

impl wprs_formatting::protocols::ProtocolContext for StyleEngineHookCtx {
    fn protocol_state(&mut self) -> &mut wprs_formatting::protocols::ProtocolState {
        &mut self.protocols
    }
}

fn json_to_raw_declarations(val: &Json) -> Vec<(Vec<u8>, wprs_php::Value)> {
    let Some(obj) = val.as_object() else {
        return Vec::new();
    };
    obj.iter()
        .map(|(k, v)| (k.as_bytes().to_vec(), wprs_php::Value::from_json(v.clone())))
        .collect()
}

fn build_css_declarations_obj(
    ctx: &mut StyleEngineHookCtx,
    spec: &Json,
) -> Result<wprs_theme::style_engine::CssDeclarations> {
    let init = json_to_raw_declarations(&spec["init"]);
    let mut obj = wprs_theme::style_engine::CssDeclarations::new(ctx, &init)?;
    if let Some(ops) = spec["ops"].as_array() {
        for step in ops {
            match step["action"].as_str().unwrap_or("") {
                "add" => {
                    let prop = step["property"].as_str().unwrap_or("").as_bytes();
                    let val = wprs_php::Value::from_json(step["value"].clone());
                    let important = step["options"]["important"].as_bool().unwrap_or(false);
                    obj.add_declaration(
                        ctx,
                        prop,
                        &val,
                        wprs_theme::style_engine::DeclarationOptions { important },
                    )?;
                }
                "add_many" => {
                    let many = json_to_raw_declarations(&step["declarations"]);
                    obj.add_declarations(ctx, &many)?;
                }
                "remove" => {
                    let prop = step["property"].as_str().unwrap_or("").as_bytes();
                    obj.remove_declaration(prop);
                }
                "remove_many" => {
                    let props: Vec<Vec<u8>> = step["properties"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(Json::as_str)
                                .map(|s| s.as_bytes().to_vec())
                                .collect()
                        })
                        .unwrap_or_default();
                    let refs: Vec<&[u8]> = props.iter().map(Vec::as_slice).collect();
                    obj.remove_declarations(&refs);
                }
                other => return Err(format!("unknown declarations action: {other}").into()),
            }
        }
    }
    Ok(obj)
}

fn decls_to_json(decls: &[(Vec<u8>, Vec<u8>)]) -> Json {
    if decls.is_empty() {
        return Json::Array(Vec::new());
    }
    let mut map = serde_json::Map::new();
    for (k, v) in decls {
        map.insert(
            String::from_utf8_lossy(k).into_owned(),
            Json::String(String::from_utf8_lossy(v).into_owned()),
        );
    }
    Json::Object(map)
}

fn decl_options_to_json(opts: &[(Vec<u8>, wprs_theme::style_engine::DeclarationOptions)]) -> Json {
    if opts.is_empty() {
        return Json::Array(Vec::new());
    }
    let mut map = serde_json::Map::new();
    for (k, o) in opts {
        if o.important {
            map.insert(
                String::from_utf8_lossy(k).into_owned(),
                json!({"important": true}),
            );
        }
    }
    if map.is_empty() {
        Json::Array(Vec::new())
    } else {
        Json::Object(map)
    }
}

fn processor_options(val: &Json) -> wprs_theme::style_engine::ProcessorOptions {
    wprs_theme::style_engine::ProcessorOptions {
        optimize: val["optimize"].as_bool().unwrap_or(false),
        prettify: val["prettify"].as_bool().unwrap_or(false),
    }
}

fn theme_style_engine(_: &str, input: Json) -> Result<Json> {
    use wprs_theme::style_engine as se;
    let mut ctx = StyleEngineHookCtx::default();
    let mut stores = se::StyleEngineStores::default();
    let op = input["op"].as_str().unwrap_or("");
    let out: Json = match op {
        "declarations" => {
            let obj = build_css_declarations_obj(&mut ctx, &input)?;
            let prettify = input["prettify"].as_bool().unwrap_or(false);
            let indent = input["indent"].as_u64().unwrap_or(0) as usize;
            let css = obj.get_declarations_string(&mut ctx, prettify, indent)?;
            json!({
                "declarations": decls_to_json(obj.get_declarations()),
                "options": decl_options_to_json(obj.get_declaration_options()),
                "css": String::from_utf8_lossy(&css),
            })
        }
        "css_rule" => {
            let selector = input["selector"].as_str().unwrap_or("").as_bytes().to_vec();
            let rules_group = input["rules_group"]
                .as_str()
                .unwrap_or("")
                .as_bytes()
                .to_vec();
            let mut rule = if input.get("declarations_object").is_some() {
                let obj = build_css_declarations_obj(&mut ctx, &input["declarations_object"])?;
                se::CssRule::new(
                    &mut ctx,
                    selector,
                    se::CssDeclarationsInput::Object(&obj),
                    rules_group,
                )?
            } else {
                let raw = json_to_raw_declarations(&input["declarations"]);
                se::CssRule::new(
                    &mut ctx,
                    selector,
                    se::CssDeclarationsInput::Raw(&raw),
                    rules_group,
                )?
            };
            if let Some(sel) = input["set_selector"].as_str() {
                rule.set_selector(sel.as_bytes().to_vec());
            }
            if let Some(rg) = input["set_rules_group"].as_str() {
                rule.set_rules_group(rg.as_bytes().to_vec());
            }
            if input.get("extra_declarations").is_some() {
                let raw = json_to_raw_declarations(&input["extra_declarations"]);
                rule.add_declarations(&mut ctx, se::CssDeclarationsInput::Raw(&raw))?;
            }
            if input.get("extra_declarations_object").is_some() {
                let obj =
                    build_css_declarations_obj(&mut ctx, &input["extra_declarations_object"])?;
                rule.add_declarations(&mut ctx, se::CssDeclarationsInput::Object(&obj))?;
            }
            let prettify = input["prettify"].as_bool().unwrap_or(false);
            let indent = input["indent"].as_u64().unwrap_or(0) as usize;
            let css = rule.get_css(&mut ctx, prettify, indent)?;
            json!({
                "selector": String::from_utf8_lossy(rule.get_selector()),
                "rules_group": String::from_utf8_lossy(rule.get_rules_group()),
                "declarations": decls_to_json(rule.get_declarations().get_declarations()),
                "options": decl_options_to_json(rule.get_declarations().get_declaration_options()),
                "css": String::from_utf8_lossy(&css),
            })
        }
        "store" => {
            let store_name = input["store_name"].as_str().unwrap_or("default");
            if stores.get_store(store_name).is_none() {
                let store_keys: Vec<String> =
                    stores.get_stores().iter().map(|(k, _)| k.clone()).collect();
                json!({
                    "store": Json::Null,
                    "stores": store_keys,
                })
            } else {
                let mut added_null: Vec<String> = Vec::new();
                {
                    let store = stores.get_store(store_name).unwrap();
                    if let Some(rename) = input["rename"].as_str() {
                        store.set_name(rename.to_string());
                    }
                    if let Some(rules) = input["rules"].as_array() {
                        for r in rules {
                            let sel = r["selector"].as_str().unwrap_or("");
                            let rg = r["rules_group"].as_str().unwrap_or("");
                            if let Some(rule) = store.add_rule(sel.as_bytes(), rg.as_bytes()) {
                                let raw = json_to_raw_declarations(&r["declarations"]);
                                rule.add_declarations(
                                    &mut ctx,
                                    se::CssDeclarationsInput::Raw(&raw),
                                )?;
                            } else {
                                added_null.push(sel.to_string());
                            }
                        }
                    }
                    if let Some(removes) = input["remove"].as_array() {
                        for sel in removes {
                            if let Some(s) = sel.as_str() {
                                store.remove_rule(s.as_bytes());
                            }
                        }
                    }
                }
                let store_keys: Vec<String> =
                    stores.get_stores().iter().map(|(k, _)| k.clone()).collect();
                let store = stores.get_store(store_name).unwrap();
                let name = store.get_name().to_string();
                let rules_snapshot: Vec<(Vec<u8>, se::CssRule)> = store.get_all_rules().to_vec();
                let rules_json = if rules_snapshot.is_empty() {
                    Json::Array(Vec::new())
                } else {
                    let mut map = serde_json::Map::new();
                    for (k, r) in &rules_snapshot {
                        let css = r.get_css(&mut ctx, false, 0)?;
                        map.insert(
                            String::from_utf8_lossy(k).into_owned(),
                            Json::String(String::from_utf8_lossy(&css).into_owned()),
                        );
                    }
                    Json::Object(map)
                };
                json!({
                    "name": name,
                    "stores": store_keys,
                    "added_null": added_null,
                    "rules": rules_json,
                })
            }
        }
        "processor" => {
            let mut processor = se::StyleEngineProcessor::default();
            if let Some(store_specs) = input["stores"].as_array() {
                for spec in store_specs {
                    let name = spec["name"].as_str().unwrap_or("");
                    if let Some(rules) = spec["rules"].as_array() {
                        for r in rules {
                            let sel = r["selector"].as_str().unwrap_or("").as_bytes();
                            let rg = r["rules_group"].as_str().unwrap_or("").as_bytes();
                            if r.get("declarations_object").is_some() {
                                let obj = build_css_declarations_obj(
                                    &mut ctx,
                                    &r["declarations_object"],
                                )?;
                                se::store_css_rule(
                                    &mut ctx,
                                    &mut stores,
                                    name,
                                    sel,
                                    se::CssDeclarationsInput::Object(&obj),
                                    rg,
                                )?;
                            } else {
                                let raw = json_to_raw_declarations(&r["declarations"]);
                                se::store_css_rule(
                                    &mut ctx,
                                    &mut stores,
                                    name,
                                    sel,
                                    se::CssDeclarationsInput::Raw(&raw),
                                    rg,
                                )?;
                            }
                        }
                    }
                    if let Some(store) = stores.get_store(name) {
                        processor.add_store(store.clone());
                    }
                }
            }
            if let Some(rules) = input["rules"].as_array() {
                let mut direct = Vec::new();
                for r in rules {
                    let sel = r["selector"].as_str().unwrap_or("").as_bytes().to_vec();
                    let rg = r["rules_group"].as_str().unwrap_or("").as_bytes().to_vec();
                    if r.get("declarations_object").is_some() {
                        let obj = build_css_declarations_obj(&mut ctx, &r["declarations_object"])?;
                        direct.push(se::CssRule::new(
                            &mut ctx,
                            sel,
                            se::CssDeclarationsInput::Object(&obj),
                            rg,
                        )?);
                    } else {
                        let raw = json_to_raw_declarations(&r["declarations"]);
                        direct.push(se::CssRule::new(
                            &mut ctx,
                            sel,
                            se::CssDeclarationsInput::Raw(&raw),
                            rg,
                        )?);
                    }
                }
                if !direct.is_empty() {
                    processor.add_rules(&mut ctx, direct)?;
                }
            }
            let css = processor.get_css(&mut ctx, processor_options(&input["options"]))?;
            Json::String(String::from_utf8_lossy(&css).into_owned())
        }
        "get_styles" => {
            let block_styles = wprs_php::Value::from_json(input["block_styles"].clone());
            let opts_json = &input["options"];
            let selector = opts_json["selector"].as_str().map(str::as_bytes);
            let context = opts_json["context"].as_str();
            let convert_vars = opts_json["convert_vars_to_classnames"]
                .as_bool()
                .unwrap_or(false);
            let result = se::wp_style_engine_get_styles(
                &mut ctx,
                &mut stores,
                &block_styles,
                &se::GetStylesOptions {
                    selector,
                    context,
                    convert_vars_to_classnames: convert_vars,
                },
            )?;
            let mut styles_map = serde_json::Map::new();
            if let Some(css) = result.css {
                styles_map.insert(
                    "css".into(),
                    Json::String(String::from_utf8_lossy(&css).into_owned()),
                );
            }
            if let Some(decls) = result.declarations {
                let mut dmap = serde_json::Map::new();
                for (k, v) in decls.0 {
                    dmap.insert(
                        String::from_utf8_lossy(&k).into_owned(),
                        crate::php_json(&v),
                    );
                }
                styles_map.insert("declarations".into(), Json::Object(dmap));
            }
            if let Some(classnames) = result.classnames {
                styles_map.insert(
                    "classnames".into(),
                    Json::String(String::from_utf8_lossy(&classnames).into_owned()),
                );
            }
            let styles_val = if styles_map.is_empty() {
                Json::Array(Vec::new())
            } else {
                Json::Object(styles_map)
            };
            let mut res = serde_json::Map::new();
            res.insert("styles".into(), styles_val);
            if let Some(ctx_name) = context.filter(|c| !c.is_empty() && *c != "0") {
                let ctx_css = se::wp_style_engine_get_stylesheet_from_context(
                    &mut ctx,
                    &mut stores,
                    ctx_name,
                    processor_options(&input["context_options"]),
                )?;
                res.insert(
                    "context_css".into(),
                    Json::String(String::from_utf8_lossy(&ctx_css).into_owned()),
                );
            }
            Json::Object(res)
        }
        "stylesheet_from_rules" => {
            enum OwnedDecls {
                Raw(Vec<(Vec<u8>, wprs_php::Value)>),
                Obj(se::CssDeclarations),
            }
            let mut owned: Vec<(Vec<u8>, OwnedDecls, Vec<u8>)> = Vec::new();
            if let Some(rules) = input["css_rules"].as_array() {
                for r in rules {
                    let sel = r["selector"].as_str().unwrap_or("").as_bytes().to_vec();
                    let rg = r["rules_group"].as_str().unwrap_or("").as_bytes().to_vec();
                    let decls = if r.get("declarations_object").is_some() {
                        OwnedDecls::Obj(build_css_declarations_obj(
                            &mut ctx,
                            &r["declarations_object"],
                        )?)
                    } else {
                        OwnedDecls::Raw(json_to_raw_declarations(&r["declarations"]))
                    };
                    owned.push((sel, decls, rg));
                }
            }
            let inputs: Vec<se::CssRuleInput<'_>> = owned
                .iter()
                .map(|(sel, decls, rg)| se::CssRuleInput {
                    selector: sel,
                    declarations: match decls {
                        OwnedDecls::Raw(r) => se::CssDeclarationsInput::Raw(r),
                        OwnedDecls::Obj(o) => se::CssDeclarationsInput::Object(o),
                    },
                    rules_group: rg,
                })
                .collect();
            let opts_json = &input["options"];
            let context = opts_json["context"].as_str();
            let css = se::wp_style_engine_get_stylesheet_from_css_rules(
                &mut ctx,
                &mut stores,
                &inputs,
                &se::StylesheetOptions {
                    context,
                    processor: processor_options(opts_json),
                },
            )?;
            let mut res = serde_json::Map::new();
            res.insert(
                "css".into(),
                Json::String(String::from_utf8_lossy(&css).into_owned()),
            );
            if let Some(ctx_name) = context.filter(|c| !c.is_empty() && *c != "0") {
                let ctx_css = se::wp_style_engine_get_stylesheet_from_context(
                    &mut ctx,
                    &mut stores,
                    ctx_name,
                    processor_options(&input["context_options"]),
                )?;
                res.insert(
                    "context_css".into(),
                    Json::String(String::from_utf8_lossy(&ctx_css).into_owned()),
                );
            }
            Json::Object(res)
        }
        "compile_css" => {
            let raw = json_to_raw_declarations(&input["declarations"]);
            let selector = input["selector"].as_str().map(str::as_bytes);
            let css = se::compile_css(&mut ctx, &raw, selector)?;
            Json::String(String::from_utf8_lossy(&css).into_owned())
        }
        other => return Err(format!("unknown theme-style-engine op: {other}").into()),
    };
    Ok(out)
}

fn theme_json_resolver(_: &str, input: Json) -> Result<Json> {
    use wprs_theme::theme_json as tj;
    let op = input["op"].as_str().unwrap_or("");
    let theme = &wprs_theme::bundled::TWENTY_TWENTY_FIVE;
    let partials = tj::partials(theme);
    let out: Json = match op {
        "theme_json_data_lifecycle" => {
            let origin = input["origin"].as_str().unwrap_or("theme");
            let mut data = tj::WpThemeJsonData::new(input["initial"].clone(), origin, &partials)?;
            if let Some(updates) = input["updates"].as_array() {
                for upd in updates {
                    data.update_with(upd.clone(), &partials)?;
                }
            }
            json!({
                "get_data": data.get_data(),
                "get_theme_json": tj::get_raw_data(data.get_theme_json()),
            })
        }
        "schema_migrate" => {
            let origin = input["origin"].as_str().unwrap_or("theme");
            tj::migrate_schema(input["doc"].clone(), origin)?
        }
        "resolver_get_core_data" => tj::get_core_data(theme),
        "resolver_get_block_data" => tj::get_block_data(theme),
        "resolver_get_theme_data" => {
            let with_supports = input["with_supports"].as_bool().unwrap_or(true);
            tj::get_theme_data(theme, with_supports)?
        }
        "resolver_get_user_data" => tj::user_raw_data(theme, json!({"version": 3}))?,
        "resolver_get_merged_data" => {
            let origin = input["origin"].as_str().unwrap_or("custom");
            tj::get_merged_data_for_origin(theme, origin, Json::Null)?
        }
        "resolver_get_resolved_theme_uris" => {
            let origin = input["origin"].as_str().unwrap_or("theme");
            let norm = tj::normalize_for_origin(input["doc"].clone(), origin, &partials)?;
            let base = input["theme_uri_base"].as_str().unwrap_or("");
            tj::get_resolved_theme_uris(&norm, base)
        }
        "resolver_resolve_theme_file_uris" => {
            let origin = input["origin"].as_str().unwrap_or("theme");
            let norm = tj::normalize_for_origin(input["doc"].clone(), origin, &partials)?;
            let base = input["theme_uri_base"].as_str().unwrap_or("");
            tj::resolve_theme_file_uris(&norm, base, &partials)?
        }
        "resolver_remove_json_comments" => tj::remove_json_comments(input["input"].clone()),
        "resolver_style_variation_has_scope" => {
            let scope = input["scope"].as_str().unwrap_or("");
            Json::Bool(tj::style_variation_has_scope(&input["variation"], scope))
        }
        "resolver_inject_variation_files" => {
            let variations = input["variations"].as_array().cloned().unwrap_or_default();
            tj::inject_variations_from_block_style_variation_files(
                input["data"].clone(),
                &variations,
            )?
        }
        "resolver_inject_styles_registry" => {
            let mut reg_map = serde_json::Map::new();
            if let Some(items) = input["register"].as_array() {
                for item in items {
                    let block = item["block"].as_str().unwrap_or("");
                    let name = item["props"]["name"].as_str().unwrap_or("");
                    let entry = reg_map
                        .entry(block.to_string())
                        .or_insert_with(|| Json::Object(serde_json::Map::new()));
                    if let Some(m) = entry.as_object_mut() {
                        m.insert(name.to_string(), item["props"].clone());
                    }
                }
            }
            tj::inject_variations_from_block_styles_registry(
                input["data"].clone(),
                &Json::Object(reg_map),
            )
        }
        "resolver_get_fields_to_translate" => tj::get_fields_to_translate(),
        "resolver_get_style_variations" => {
            let scope = input["scope"].as_str().unwrap_or("theme");
            Json::Array(tj::style_variations(theme, scope)?)
        }
        "register_partials" => {
            let variations = input["variations"].as_array().cloned().unwrap_or_default();
            let already: Vec<(String, String)> = input["already_registered"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|p| {
                            Some((p[0].as_str()?.to_string(), p[1].as_str()?.to_string()))
                        })
                        .collect()
                })
                .unwrap_or_default();
            let added = tj::register_block_style_variations_from_theme_json_partials(
                &variations,
                &already,
            )?;
            // Return in the same block order as PHP test harness iterates `$case['blocks']`.
            let blocks: Vec<&str> = input["blocks"]
                .as_array()
                .map(|a| a.iter().filter_map(Json::as_str).collect())
                .unwrap_or_default();
            let mut out_items = Vec::new();
            for blk in blocks {
                for (b, n, l) in &added {
                    if b == blk {
                        out_items.push(json!({"block": b, "name": n, "label": l}));
                    }
                }
            }
            Json::Array(out_items)
        }
        other => return Err(format!("unknown theme-json-resolver op: {other}").into()),
    };
    Ok(crate::php_json(&wprs_php::Value::from_json(out)))
}

fn http_client(function: &str, input: Json) -> Result<Json> {
    struct VectorHttpCtx {
        hooks: wprs_hooks::Hooks<Self>,
        home: String,
        config: wprs_http_client::HttpConfig,
    }
    impl wprs_hooks::HookContext for VectorHttpCtx {
        fn hooks(&mut self) -> &mut wprs_hooks::Hooks<Self> {
            &mut self.hooks
        }
    }
    impl wprs_http_client::HttpContext for VectorHttpCtx {
        fn home_url(&mut self) -> String {
            self.home.clone()
        }
        fn site_url(&mut self) -> String {
            self.home.clone()
        }
        fn wp_version(&self) -> &str {
            "7.1.4"
        }
        fn http_config(&self) -> wprs_http_client::HttpConfig {
            self.config.clone()
        }
        fn temp_dir(&self) -> std::path::PathBuf {
            std::env::temp_dir()
        }
    }

    let home = input
        .get("home")
        .and_then(Json::as_str)
        .unwrap_or("http://example.com")
        .to_string();
    let config = wprs_http_client::HttpConfig {
        proxy_host: input
            .get("proxy_host")
            .and_then(Json::as_str)
            .map(str::to_string),
        proxy_port: input
            .get("proxy_port")
            .and_then(Json::as_u64)
            .and_then(|p| u16::try_from(p).ok()),
        proxy_username: input
            .get("proxy_username")
            .and_then(Json::as_str)
            .map(str::to_string),
        proxy_password: input
            .get("proxy_password")
            .and_then(Json::as_str)
            .map(str::to_string),
        proxy_bypass_hosts: input
            .get("proxy_bypass_hosts")
            .and_then(Json::as_str)
            .map(str::to_string),
        ..Default::default()
    };
    let mut ctx = VectorHttpCtx {
        hooks: wprs_hooks::Hooks::new(std::sync::Arc::new(wprs_hooks::Registry::default())),
        home,
        config,
    };

    match function {
        "wp_http_validate_url" => {
            let url = input.get("url").and_then(Json::as_str).unwrap_or("");
            Ok(
                match wprs_http_client::wp_http_validate_url(&mut ctx, url) {
                    Some(v) => Json::String(v),
                    None => Json::Bool(false),
                },
            )
        }
        "WP_Http::make_absolute_url" => {
            let rel = input.get("relative").and_then(Json::as_str).unwrap_or("");
            let base = input.get("base").and_then(Json::as_str).unwrap_or("");
            Ok(Json::String(wprs_http_client::make_absolute_url(rel, base)))
        }
        "WP_Http::is_ip_address" => {
            let ip = input.get("ip").and_then(Json::as_str).unwrap_or("");
            Ok(match wprs_http_client::is_ip_address(ip) {
                Some(v) => json!(v),
                None => Json::Bool(false),
            })
        }
        "wp_remote_request" => {
            let url = input.get("url").and_then(Json::as_str).unwrap_or("");
            let method = input
                .get("method")
                .and_then(Json::as_str)
                .unwrap_or("GET")
                .to_string();
            let safe = input.get("safe").and_then(Json::as_bool).unwrap_or(false);
            let mut args = wprs_http_client::RequestArgs {
                method,
                ..Default::default()
            };
            if let Some(r) = input.get("redirection").and_then(Json::as_i64) {
                args.redirection = Some(r as i32);
            }
            if let Some(b) = input.get("body").and_then(Json::as_str) {
                args.body = Some(b.as_bytes().to_vec());
            }
            if let Some(hdrs) = input.get("headers").and_then(Json::as_object) {
                for (k, v) in hdrs {
                    if let Some(vs) = v.as_str() {
                        args.headers.push((k.clone(), vs.to_string()));
                    }
                }
            }
            if safe {
                args.reject_unsafe_urls = Some(true);
            }
            match wprs_http_client::wp_remote_request(&mut ctx, url, args) {
                Ok(resp) => {
                    let mut headers_obj = serde_json::Map::new();
                    for (k, v) in resp.headers.iter() {
                        match v {
                            wprs_http_client::HeaderValue::Single(s) => {
                                headers_obj.insert(k.to_string(), Json::String(s.clone()));
                            }
                            wprs_http_client::HeaderValue::Multiple(vec) => {
                                headers_obj.insert(
                                    k.to_string(),
                                    Json::Array(vec.iter().cloned().map(Json::String).collect()),
                                );
                            }
                        }
                    }
                    let cookies: Vec<Json> = resp
                        .cookies
                        .iter()
                        .map(|c| {
                            json!({
                                "name": c.name,
                                "value": c.value,
                                "path": c.path,
                            })
                        })
                        .collect();
                    Ok(json!({
                        "ok": true,
                        "code": wprs_http_client::wp_remote_retrieve_response_code(&resp),
                        "message": wprs_http_client::wp_remote_retrieve_response_message(&resp),
                        "body": String::from_utf8_lossy(wprs_http_client::wp_remote_retrieve_body(&resp)),
                        "headers": headers_obj,
                        "cookies": cookies,
                    }))
                }
                Err(err) => Ok(json!({
                    "ok": false,
                    "code": err.code,
                    "message": err.message,
                })),
            }
        }
        "wp_remote_fopen" => {
            let url = input.get("url").and_then(Json::as_str).unwrap_or("");
            Ok(match wprs_http_client::wp_remote_fopen(&mut ctx, url) {
                Some(body) => Json::String(String::from_utf8_lossy(&body).into_owned()),
                None => Json::Bool(false),
            })
        }
        "wp_remote_retrieve_cookie" => {
            let url = input.get("url").and_then(Json::as_str).unwrap_or("");
            let cookie_name = input
                .get("cookie_name")
                .and_then(Json::as_str)
                .unwrap_or("");
            let resp = wprs_http_client::wp_remote_get(
                &mut ctx,
                url,
                wprs_http_client::RequestArgs::default(),
            );
            Ok(match resp {
                Ok(r) => match wprs_http_client::wp_remote_retrieve_cookie(&r, cookie_name) {
                    Some(c) => json!({
                        "name": c.name,
                        "value": c.value,
                        "path": c.path,
                    }),
                    None => Json::Null,
                },
                Err(_) => Json::Null,
            })
        }
        "wp_remote_retrieve_cookie_value" => {
            let url = input.get("url").and_then(Json::as_str).unwrap_or("");
            let cookie_name = input
                .get("cookie_name")
                .and_then(Json::as_str)
                .unwrap_or("");
            let resp = wprs_http_client::wp_remote_get(
                &mut ctx,
                url,
                wprs_http_client::RequestArgs::default(),
            );
            Ok(match resp {
                Ok(r) => match wprs_http_client::wp_remote_retrieve_cookie_value(&r, cookie_name) {
                    Some("") | None => Json::Null,
                    Some(v) => Json::String(v.to_string()),
                },
                Err(_) => Json::Null,
            })
        }
        "wp_oembed_add_provider" => {
            let format = input.get("format").and_then(Json::as_str).unwrap_or("");
            let provider = input.get("provider").and_then(Json::as_str).unwrap_or("");
            let regex = input.get("regex").and_then(Json::as_bool).unwrap_or(false);
            let url = input.get("url").and_then(Json::as_str).unwrap_or("");
            let mut oembed = wprs_http_client::oembed::WpOEmbed::new(&mut ctx);
            oembed.add_provider(format, provider, regex);
            Ok(match oembed.get_provider(&mut ctx, url, false) {
                Some(p) => Json::String(p),
                None => Json::Bool(false),
            })
        }
        "wp_oembed_remove_provider" => {
            let format = input.get("format").and_then(Json::as_str).unwrap_or("");
            let url = input.get("url").and_then(Json::as_str).unwrap_or("");
            let mut oembed = wprs_http_client::oembed::WpOEmbed::new(&mut ctx);
            let removed = oembed.remove_provider(format);
            let provider = match oembed.get_provider(&mut ctx, url, false) {
                Some(p) => Json::String(p),
                None => Json::Bool(false),
            };
            Ok(json!({
                "removed": removed,
                "provider": provider,
            }))
        }
        "WP_oEmbed::get_provider" => {
            let url = input.get("url").and_then(Json::as_str).unwrap_or("");
            let discover = input
                .get("discover")
                .and_then(Json::as_bool)
                .unwrap_or(true);
            let oembed = wprs_http_client::oembed::WpOEmbed::new(&mut ctx);
            Ok(match oembed.get_provider(&mut ctx, url, discover) {
                Some(p) => Json::String(p),
                None => Json::Bool(false),
            })
        }
        "WP_oEmbed::get_data" => {
            let url = input.get("url").and_then(Json::as_str).unwrap_or("");
            let discover = input
                .get("discover")
                .and_then(Json::as_bool)
                .unwrap_or(true);
            let oembed = wprs_http_client::oembed::WpOEmbed::new(&mut ctx);
            let args = wprs_http_client::oembed::OEmbedArgs {
                discover,
                ..Default::default()
            };
            Ok(match oembed.get_data(&mut ctx, url, &args) {
                Some(data) => Json::Object(data),
                None => Json::Bool(false),
            })
        }
        "WP_oEmbed::get_html" => {
            let url = input.get("url").and_then(Json::as_str).unwrap_or("");
            let discover = input
                .get("discover")
                .and_then(Json::as_bool)
                .unwrap_or(true);
            let oembed = wprs_http_client::oembed::WpOEmbed::new(&mut ctx);
            let args = wprs_http_client::oembed::OEmbedArgs {
                discover,
                ..Default::default()
            };
            Ok(match oembed.get_html(&mut ctx, url, &args) {
                Some(html) => Json::String(html),
                None => Json::Bool(false),
            })
        }
        "wp_oembed_get" => {
            let url = input.get("url").and_then(Json::as_str).unwrap_or("");
            let discover = input
                .get("discover")
                .and_then(Json::as_bool)
                .unwrap_or(true);
            let args = wprs_http_client::oembed::OEmbedArgs {
                discover,
                ..Default::default()
            };
            Ok(
                match wprs_http_client::oembed::wp_oembed_get(&mut ctx, url, &args) {
                    Some(html) => Json::String(html),
                    None => Json::Bool(false),
                },
            )
        }
        "wp_oembed_ensure_format" => {
            let fmt = input.get("format").and_then(Json::as_str).unwrap_or("");
            Ok(Json::String(
                wprs_http_client::oembed::wp_oembed_ensure_format(fmt).to_string(),
            ))
        }
        "WP_HTTP_Proxy" => {
            let url = input.get("url").and_then(Json::as_str).unwrap_or("");
            let proxy = wprs_http_client::WpHttpProxy::new(&ctx);
            Ok(json!({
                "is_enabled": proxy.is_enabled(),
                "use_authentication": proxy.use_authentication(),
                "host": proxy.host(),
                "port": proxy.port(),
                "username": proxy.username(),
                "password": proxy.password(),
                "authentication": proxy.authentication(),
                "authentication_header": proxy.authentication_header(),
                "send_through_proxy": proxy.send_through_proxy(&mut ctx, url),
            }))
        }
        _ => Err(format!("unknown http_client vector {function}").into()),
    }
}

fn theme_json_methods(_: &str, input: Json) -> Result<Json> {
    let op = input["op"].as_str().unwrap_or("");
    let theme = &wprs_theme::bundled::TWENTY_TWENTY_FIVE;
    let partials = wprs_theme::theme_json::partials(theme);
    let out: Json = match op {
        "convert_custom_properties" => {
            Json::String(wprs_theme::theme_json::convert_custom_properties(
                input["input"].as_str().unwrap_or(""),
            ))
        }
        "resolve_custom_css_format" => {
            wprs_theme::theme_json::resolve_custom_css_format(input["tree"].clone())
        }
        "maybe_opt_in_into_settings" => {
            wprs_theme::theme_json::maybe_opt_in_into_settings(input["theme_json"].clone())
        }
        "unwrap_shared_block_style_variations" => {
            wprs_theme::theme_json::unwrap_shared_block_style_variations(
                input["theme_json"].clone(),
                &input["valid_variations"],
            )
        }
        "get_metadata_boolean" => wprs_theme::theme_json::get_metadata_boolean(
            &input["data"],
            &input["path"],
            input["default"].as_bool().unwrap_or(false),
        ),
        "should_override_preset" => {
            let path: Vec<&str> = input["path"]
                .as_array()
                .map(|a| a.iter().filter_map(Json::as_str).collect())
                .unwrap_or_default();
            wprs_theme::theme_json::should_override_preset(
                &input["theme_json"],
                &path,
                &input["override"],
            )
        }
        "get_default_slugs" => {
            let path: Vec<&str> = input["node_path"]
                .as_array()
                .map(|a| a.iter().filter_map(Json::as_str).collect())
                .unwrap_or_default();
            wprs_theme::theme_json::get_default_slugs(&input["data"], &path)
        }
        "get_name_from_defaults" => {
            let norm = wprs_theme::theme_json::normalize_for_origin(
                input["doc"].clone(),
                "default",
                &partials,
            )?;
            let base_path: Vec<&str> = input["base_path"]
                .as_array()
                .map(|a| a.iter().filter_map(Json::as_str).collect())
                .unwrap_or_default();
            match wprs_theme::theme_json::get_name_from_defaults(
                &norm,
                input["slug"].as_str().unwrap_or(""),
                &base_path,
            ) {
                Some(name) => Json::String(name),
                None => Json::Null,
            }
        }
        "filter_slugs" => {
            let slugs: Vec<String> = input["slugs"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            wprs_theme::theme_json::filter_slugs(&input["node"], &slugs)
        }
        "merge" => {
            let base = wprs_theme::theme_json::normalize_for_origin(
                input["base"].clone(),
                input["base_origin"].as_str().unwrap_or("default"),
                &partials,
            )?;
            let incoming = wprs_theme::theme_json::normalize_for_origin(
                input["incoming"].clone(),
                input["incoming_origin"].as_str().unwrap_or("theme"),
                &partials,
            )?;
            wprs_theme::theme_json::merge_theme_json(base, &incoming)?
        }
        "replace_slug_in_string" => Json::String(wprs_theme::stylesheet::replace_slug_in_string(
            input["input"].as_str().unwrap_or(""),
            input["slug"].as_str().unwrap_or(""),
        )),
        "flatten_tree" => wprs_theme::stylesheet::flatten_tree(
            &input["tree"],
            input["prefix"].as_str().unwrap_or(""),
            input["token"].as_str().unwrap_or("--"),
        )?,
        "get_settings_values_by_slug" => {
            let origins: Vec<&str> = input["origins"]
                .as_array()
                .map(|a| a.iter().filter_map(Json::as_str).collect())
                .unwrap_or_default();
            wprs_theme::stylesheet::get_settings_values_by_slug(
                &input["settings"],
                &input["preset_metadata"],
                &origins,
            )?
        }
        "get_settings_slugs" => {
            let origins_vec: Option<Vec<&str>> = input
                .get("origins")
                .and_then(Json::as_array)
                .map(|a| a.iter().filter_map(Json::as_str).collect());
            wprs_theme::stylesheet::get_settings_slugs(
                &input["settings"],
                &input["preset_metadata"],
                origins_vec.as_deref(),
            )?
        }
        "compute_preset_vars" => {
            let origins: Vec<&str> = input["origins"]
                .as_array()
                .map(|a| a.iter().filter_map(Json::as_str).collect())
                .unwrap_or_default();
            wprs_theme::stylesheet::compute_preset_vars_list(&input["settings"], &origins)?
        }
        "compute_theme_vars" => wprs_theme::stylesheet::compute_theme_vars(&input["settings"])?,
        "get_setting_nodes" => wprs_theme::stylesheet::get_setting_nodes(
            &input["theme_json"],
            input.get("selectors").unwrap_or(&Json::Null),
        ),
        "get_blocks_metadata" => {
            let all = wprs_theme::stylesheet::get_blocks_metadata(&partials);
            let mut pick = serde_json::Map::new();
            if let Some(blocks) = input["blocks"].as_array() {
                for b in blocks {
                    if let Some(name) = b.as_str()
                        && let Some(val) = all.get(name)
                    {
                        pick.insert(name.to_owned(), val.clone());
                    }
                }
            }
            Json::Object(pick)
        }
        "get_valid_block_style_variations" => {
            if let Some(meta) = input.get("blocks_metadata") {
                wprs_theme::stylesheet::get_valid_block_style_variations(meta, &partials)
            } else {
                let all = wprs_theme::stylesheet::get_valid_block_style_variations(
                    &Json::Null,
                    &partials,
                );
                let mut pick = serde_json::Map::new();
                if let Some(blocks) = input["blocks"].as_array() {
                    for b in blocks {
                        if let Some(name) = b.as_str()
                            && let Some(val) = all.get(name)
                        {
                            pick.insert(name.to_owned(), val.clone());
                        }
                    }
                }
                Json::Object(pick)
            }
        }
        "get_block_nodes" => {
            let opts = input.get("options").unwrap_or(&Json::Null);
            let include_variations = opts
                .get("include_block_style_variations")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            let include_node_paths_only = opts
                .get("include_node_paths_only")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            wprs_theme::stylesheet::get_block_nodes(
                &input["theme_json"],
                input.get("selectors").unwrap_or(&Json::Null),
                include_variations,
                include_node_paths_only,
                &partials,
            )
        }
        "get_svg_filters" => {
            let norm = wprs_theme::theme_json::normalize_for_origin(
                input["doc"].clone(),
                input["origin"].as_str().unwrap_or("theme"),
                &partials,
            )?;
            let origins: Vec<&str> = input["origins"]
                .as_array()
                .map(|a| a.iter().filter_map(Json::as_str).collect())
                .unwrap_or_default();
            Json::String(wprs_theme::stylesheet::get_svg_filters(&norm, &origins)?)
        }
        "wp_filter_global_styles_post" => {
            let global_settings = &wprs_theme::theme_json::theme_merged(theme)["settings"];
            Json::String(wprs_theme::stylesheet::filter_global_styles_post(
                input["data"].as_str().unwrap_or(""),
                &partials,
                global_settings,
                false,
            )?)
        }
        "wp_enqueue_global_styles_css_custom_properties" => {
            let merged = wprs_theme::theme_json::theme_merged(theme);
            let (enqueued, inline) =
                wprs_theme::global_styles::enqueue_global_styles_css_custom_properties_for_data(
                    merged,
                )?;
            json!({
                "enqueued": enqueued,
                "inline": inline,
            })
        }
        other => return Err(format!("unknown theme-json-methods op: {other}").into()),
    };
    Ok(crate::php_json(&wprs_php::Value::from_json(out)))
}

fn duotone_methods(_: &str, input: Json) -> Result<Json> {
    use wprs_theme::duotone;

    let op = input["op"].as_str().unwrap_or("");
    let theme = &wprs_theme::bundled::TWENTY_TWENTY_FIVE;
    let merged = wprs_theme::theme_json::theme_merged(theme);
    let rgba_json = |c: Option<duotone::Rgba>| match c {
        Some(c) => json!({ "r": c.r, "g": c.g, "b": c.b, "a": c.a }),
        None => Json::Null,
    };
    let out: Json = match op {
        "colord_clamp" => json!(duotone::colord_clamp(
            input["number"].as_f64().unwrap_or(0.0),
            input["min"].as_f64().unwrap_or(0.0),
            input["max"].as_f64().unwrap_or(1.0),
        )),
        "colord_clamp_hue" => json!(duotone::colord_clamp_hue(
            input["degrees"].as_f64().unwrap_or(0.0)
        )),
        "colord_parse_hue" => json!(duotone::colord_parse_hue(
            input["value"].as_f64().unwrap_or(0.0),
            input["unit"].as_str().unwrap_or("deg"),
        )),
        "colord_parse_hex" => rgba_json(duotone::colord_parse_hex(
            input["hex"].as_str().unwrap_or(""),
        )),
        "colord_clamp_rgba" => {
            let c = duotone::colord_clamp_rgba(duotone::Rgba {
                r: input["rgba"]["r"].as_f64().unwrap_or(0.0),
                g: input["rgba"]["g"].as_f64().unwrap_or(0.0),
                b: input["rgba"]["b"].as_f64().unwrap_or(0.0),
                a: input["rgba"]["a"].as_f64().unwrap_or(0.0),
            });
            json!({ "r": c.r, "g": c.g, "b": c.b, "a": c.a })
        }
        "colord_parse_rgba_string" => rgba_json(duotone::colord_parse_rgba_string(
            input["input"].as_str().unwrap_or(""),
        )),
        "colord_clamp_hsla" => {
            let c = duotone::colord_clamp_hsla(duotone::Hsla {
                h: input["hsla"]["h"].as_f64().unwrap_or(0.0),
                s: input["hsla"]["s"].as_f64().unwrap_or(0.0),
                l: input["hsla"]["l"].as_f64().unwrap_or(0.0),
                a: input["hsla"]["a"].as_f64().unwrap_or(0.0),
            });
            json!({ "h": c.h, "s": c.s, "l": c.l, "a": c.a })
        }
        "colord_hsva_to_rgba" => {
            let c = duotone::colord_hsva_to_rgba(duotone::Hsva {
                h: input["hsva"]["h"].as_f64().unwrap_or(0.0),
                s: input["hsva"]["s"].as_f64().unwrap_or(0.0),
                v: input["hsva"]["v"].as_f64().unwrap_or(0.0),
                a: input["hsva"]["a"].as_f64().unwrap_or(0.0),
            });
            json!({ "r": c.r, "g": c.g, "b": c.b, "a": c.a })
        }
        "colord_hsla_to_hsva" => {
            let c = duotone::colord_hsla_to_hsva(duotone::Hsla {
                h: input["hsla"]["h"].as_f64().unwrap_or(0.0),
                s: input["hsla"]["s"].as_f64().unwrap_or(0.0),
                l: input["hsla"]["l"].as_f64().unwrap_or(0.0),
                a: input["hsla"]["a"].as_f64().unwrap_or(0.0),
            });
            json!({ "h": c.h, "s": c.s, "v": c.v, "a": c.a })
        }
        "colord_hsla_to_rgba" => {
            let c = duotone::colord_hsla_to_rgba(duotone::Hsla {
                h: input["hsla"]["h"].as_f64().unwrap_or(0.0),
                s: input["hsla"]["s"].as_f64().unwrap_or(0.0),
                l: input["hsla"]["l"].as_f64().unwrap_or(0.0),
                a: input["hsla"]["a"].as_f64().unwrap_or(0.0),
            });
            json!({ "r": c.r, "g": c.g, "b": c.b, "a": c.a })
        }
        "colord_parse_hsla_string" => rgba_json(duotone::colord_parse_hsla_string(
            input["input"].as_str().unwrap_or(""),
        )),
        "colord_parse" => rgba_json(duotone::colord_parse(input["input"].as_str().unwrap_or(""))),
        "get_slug_from_attribute" => {
            Json::String(duotone::get_slug_from_attribute(&input["attr"])?)
        }
        "is_preset" => {
            let presets = duotone::get_all_global_styles_presets_from_data(merged)?;
            Json::Bool(duotone::is_preset_in(&input["attr"], &presets)?)
        }
        "get_css_custom_property_name" => Json::String(duotone::get_css_custom_property_name(
            input["slug"].as_str().unwrap_or(""),
        )),
        "get_filter_id" => {
            Json::String(duotone::get_filter_id(input["slug"].as_str().unwrap_or("")))
        }
        "get_css_var" => Json::String(duotone::get_css_var(input["slug"].as_str().unwrap_or(""))),
        "get_filter_url" => Json::String(duotone::get_filter_url(
            input["filter_id"].as_str().unwrap_or(""),
        )),
        "get_filter_svg" => {
            let colors: Vec<String> = input["colors"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(Json::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            Json::String(duotone::get_filter_svg(
                input["filter_id"].as_str().unwrap_or(""),
                &colors,
            ))
        }
        "get_filter_css_property_value_from_preset" => Json::String(
            duotone::get_filter_css_property_value_from_preset(&input["preset"]),
        ),
        "get_svg_definitions" => {
            let sources = input["sources"].as_object().cloned().unwrap_or_default();
            Json::String(duotone::get_svg_definitions(&sources))
        }
        "get_global_styles_presets" => {
            let sources = input["sources"].as_object().cloned().unwrap_or_default();
            Json::String(duotone::get_global_styles_presets(&sources))
        }
        "get_all_global_styles_presets" => {
            Json::Object(duotone::get_all_global_styles_presets_from_data(merged)?)
        }
        "get_all_global_style_block_names" => {
            Json::Object(duotone::get_all_global_style_block_names_for_theme(theme)?)
        }
        "register_duotone_support" => {
            let mut bt = input["block_type"].clone();
            duotone::register_duotone_support(&mut bt);
            bt
        }
        "migrate_experimental_duotone_support_flag" => {
            duotone::migrate_experimental_duotone_support_flag(
                input["settings"].clone(),
                &input["metadata"],
            )
        }
        "get_selector" => match duotone::get_selector(&input["block_type"]) {
            Some(s) => Json::String(s),
            None => Json::Null,
        },
        "restore_image_outer_container" => {
            let out = duotone::restore_image_outer_container(
                input["content"].as_str().unwrap_or("").as_bytes(),
                input["has_theme_json"].as_bool().unwrap_or(false),
            );
            Json::String(String::from_utf8_lossy(&out).into_owned())
        }
        "add_editor_settings" => {
            let presets = duotone::get_all_global_styles_presets_from_data(merged)?;
            duotone::add_editor_settings(input["settings"].clone(), &presets)
        }
        "enqueue_and_output" => {
            // Simulate enqueue_block_css, enqueue_custom_filter, enqueue_global_styles_preset,
            // output_block_styles, output_global_styles, output_footer_assets.
            let presets = duotone::get_all_global_styles_presets_from_data(merged)?;
            let mut block_css: Vec<(String, String)> = Vec::new();
            let mut used_svg = serde_json::Map::new();
            let mut used_presets = serde_json::Map::new();
            for step in input["steps"].as_array().into_iter().flatten() {
                match step["kind"].as_str().unwrap_or("") {
                    "block_css" => {
                        let fid = step["filter_id"].as_str().unwrap_or("");
                        let sel = step["selector"].as_str().unwrap_or("");
                        let val = step["value"].as_str().unwrap_or("");
                        block_css
                            .push((duotone::scope_block_css_selector(fid, sel), val.to_owned()));
                    }
                    "custom" => {
                        let fid = step["filter_id"].as_str().unwrap_or("");
                        let sel = step["selector"].as_str().unwrap_or("");
                        let val = step["value"].as_str().unwrap_or("");
                        used_svg.insert(fid.to_owned(), step["filter_data"].clone());
                        block_css
                            .push((duotone::scope_block_css_selector(fid, sel), val.to_owned()));
                    }
                    "preset" => {
                        let fid = step["filter_id"].as_str().unwrap_or("");
                        let sel = step["selector"].as_str().unwrap_or("");
                        let val = step["value"].as_str().unwrap_or("");
                        if let Some(p) = presets.get(fid) {
                            used_presets.insert(fid.to_owned(), p.clone());
                            used_svg.insert(fid.to_owned(), p.clone());
                            block_css.push((
                                duotone::scope_block_css_selector(fid, sel),
                                val.to_owned(),
                            ));
                        }
                    }
                    _ => {}
                }
            }
            let block_styles: String = block_css
                .iter()
                .map(|(s, v)| format!("{s}{{filter:{v};}}"))
                .collect();
            let global_styles = if used_presets.is_empty() {
                String::new()
            } else {
                duotone::get_global_styles_presets(&used_presets)
            };
            let footer_svgs = if used_svg.is_empty() {
                String::new()
            } else {
                duotone::get_svg_definitions(&used_svg)
            };
            json!({
                "block_styles": block_styles,
                "global_styles": global_styles,
                "footer_svgs": footer_svgs,
            })
        }
        other => return Err(format!("unknown duotone-methods op: {other}").into()),
    };
    Ok(crate::php_json(&wprs_php::Value::from_json(out)))
}

fn block_template_to_json(t: &wprs_theme::block_templates::BlockTemplate) -> Json {
    serde_json::json!({
        "id": t.id,
        "theme": t.theme,
        "slug": t.slug,
        "type": t.kind,
        "source": t.source,
        "origin": t.origin,
        "content": t.content,
        "title": t.title,
        "description": t.description,
        "status": t.status,
        "wp_id": t.wp_id,
        "has_theme_file": t.has_theme_file,
        "is_custom": t.is_custom,
        "author": t.author,
        "plugin": t.plugin,
        "post_types": t.post_types,
        "area": t.area,
        "modified": t.modified,
        "date": t.date,
    })
}

fn block_template_from_json(v: &Json) -> wprs_theme::block_templates::BlockTemplate {
    let mut t = wprs_theme::block_templates::BlockTemplate::default();
    if let Some(s) = v.get("id").and_then(Json::as_str) {
        t.id = s.to_string();
    }
    if let Some(s) = v.get("theme").and_then(Json::as_str) {
        t.theme = s.to_string();
    }
    if let Some(s) = v.get("slug").and_then(Json::as_str) {
        t.slug = s.to_string();
    }
    if let Some(s) = v.get("type").and_then(Json::as_str) {
        t.kind = s.to_string();
    }
    if let Some(s) = v.get("source").and_then(Json::as_str) {
        t.source = s.to_string();
    }
    if let Some(s) = v.get("origin").and_then(Json::as_str) {
        t.origin = Some(s.to_string());
    }
    if let Some(s) = v.get("content").and_then(Json::as_str) {
        t.content = s.to_string();
    }
    if let Some(s) = v.get("title").and_then(Json::as_str) {
        t.title = s.to_string();
    }
    if let Some(s) = v.get("description").and_then(Json::as_str) {
        t.description = s.to_string();
    }
    if let Some(s) = v.get("status").and_then(Json::as_str) {
        t.status = s.to_string();
    }
    t.wp_id = v.get("wp_id").and_then(Json::as_i64);
    t.has_theme_file = v
        .get("has_theme_file")
        .and_then(Json::as_bool)
        .unwrap_or(false);
    if let Some(b) = v.get("is_custom").and_then(Json::as_bool) {
        t.is_custom = b;
    }
    t.author = v.get("author").and_then(Json::as_i64);
    t.plugin = v
        .get("plugin")
        .and_then(Json::as_str)
        .map(ToString::to_string);
    t.post_types = v.get("post_types").and_then(Json::as_array).map(|arr| {
        arr.iter()
            .filter_map(Json::as_str)
            .map(ToString::to_string)
            .collect()
    });
    t.area = v
        .get("area")
        .and_then(Json::as_str)
        .map(ToString::to_string);
    t.modified = v
        .get("modified")
        .and_then(Json::as_str)
        .map(ToString::to_string);
    t.date = v
        .get("date")
        .and_then(Json::as_str)
        .map(ToString::to_string);
    t
}

fn block_template_api(_: &str, input: Json) -> Result<Json> {
    use serde_json::json;
    use wprs_theme::block_templates as bt;
    let op = input.get("op").and_then(Json::as_str).unwrap_or("");
    let out = match op {
        "default_template" => {
            let t = bt::BlockTemplate::default();
            json!({
                "title": t.title,
                "content": t.content,
                "description": t.description,
                "source": t.source,
                "is_custom": t.is_custom,
                "plugin": t.plugin,
                "origin": t.origin,
                "wp_id": t.wp_id,
                "author": t.author,
                "post_types": t.post_types,
                "area": t.area,
                "modified": t.modified,
                "date": t.date,
            })
        }
        "registry_scenario" => {
            let theme_name = input
                .get("theme")
                .and_then(Json::as_str)
                .unwrap_or("twentytwentyfive");
            let mut reg = bt::BlockTemplatesRegistry::new();
            let mut results = Vec::new();
            for step in input
                .get("steps")
                .and_then(Json::as_array)
                .into_iter()
                .flatten()
            {
                let action = step.get("action").and_then(Json::as_str).unwrap_or("");
                let r = match action {
                    "register" => {
                        let name = step.get("name").and_then(Json::as_str);
                        let args_val = step.get("args");
                        let args = bt::RegisterTemplateArgs {
                            title: args_val
                                .and_then(|a| a.get("title"))
                                .and_then(Json::as_str)
                                .map(ToString::to_string),
                            description: args_val
                                .and_then(|a| a.get("description"))
                                .and_then(Json::as_str)
                                .map(ToString::to_string),
                            content: args_val
                                .and_then(|a| a.get("content"))
                                .and_then(Json::as_str)
                                .map(ToString::to_string),
                            post_types: args_val
                                .and_then(|a| a.get("post_types"))
                                .and_then(Json::as_array)
                                .map(|arr| {
                                    arr.iter()
                                        .filter_map(Json::as_str)
                                        .map(ToString::to_string)
                                        .collect()
                                }),
                        };
                        match bt::register_block_template(&mut reg, name, args, theme_name) {
                            Ok(t) => json!({"ok": true, "template": block_template_to_json(&t)}),
                            Err(e) => json!({"ok": false, "code": e.code, "message": e.message}),
                        }
                    }
                    "unregister" => {
                        let name = step.get("name").and_then(Json::as_str);
                        match bt::unregister_block_template(&mut reg, name) {
                            Ok(t) => json!({"ok": true, "template": block_template_to_json(&t)}),
                            Err(e) => json!({"ok": false, "code": e.code, "message": e.message}),
                        }
                    }
                    "is_registered" => {
                        let name = step.get("name").and_then(Json::as_str);
                        json!(reg.is_registered(name))
                    }
                    "get_registered" => {
                        let name = step.get("name").and_then(Json::as_str);
                        match reg.get_registered(name) {
                            Some(t) => block_template_to_json(t),
                            None => Json::Null,
                        }
                    }
                    "get_by_slug" => {
                        let slug = step.get("slug").and_then(Json::as_str).unwrap_or("");
                        match reg.get_by_slug(slug) {
                            Some(t) => block_template_to_json(t),
                            None => Json::Null,
                        }
                    }
                    "get_all_registered" => {
                        let mut map = serde_json::Map::new();
                        for (k, t) in reg.get_all_registered() {
                            map.insert(k.clone(), block_template_to_json(t));
                        }
                        Json::Object(map)
                    }
                    "get_by_query" => {
                        let qv = step.get("query");
                        let q = bt::RegistryQuery {
                            slug_in: qv
                                .and_then(|q| q.get("slug__in"))
                                .and_then(Json::as_array)
                                .map(|a| {
                                    a.iter()
                                        .filter_map(Json::as_str)
                                        .map(ToString::to_string)
                                        .collect()
                                })
                                .unwrap_or_default(),
                            slug_not_in: qv
                                .and_then(|q| q.get("slug__not_in"))
                                .and_then(Json::as_array)
                                .map(|a| {
                                    a.iter()
                                        .filter_map(Json::as_str)
                                        .map(ToString::to_string)
                                        .collect()
                                })
                                .unwrap_or_default(),
                            post_type: qv
                                .and_then(|q| q.get("post_type"))
                                .and_then(Json::as_str)
                                .unwrap_or("")
                                .to_string(),
                        };
                        let mut map = serde_json::Map::new();
                        for (k, t) in reg.get_by_query(&q) {
                            map.insert(k, block_template_to_json(&t));
                        }
                        Json::Object(map)
                    }
                    other => return Err(format!("unknown registry step: {other}").into()),
                };
                results.push(r);
            }
            Json::Array(results)
        }
        "strip_suffix" => {
            let file = input.get("file").and_then(Json::as_str).unwrap_or("");
            json!(bt::strip_template_file_suffix(file))
        }
        "viewport_meta_tag" => json!(bt::block_template_viewport_meta_tag()),
        "render_title_tag" => {
            let title = input.get("title").and_then(Json::as_str).unwrap_or("");
            json!(bt::block_template_render_title_tag(title))
        }
        "empty_warning" => {
            let t = bt::BlockTemplate {
                title: input
                    .get("title")
                    .and_then(Json::as_str)
                    .unwrap_or("")
                    .to_string(),
                ..Default::default()
            };
            let edit_link = input.get("edit_link").and_then(Json::as_str).unwrap_or("");
            json!(bt::render_empty_block_template_warning(&t, edit_link))
        }
        "add_loader_filters" => {
            let has_find = input
                .get("has_find_template")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            let supports = input
                .get("supports_block_templates")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            json!(bt::add_template_loader_filters(has_find, supports))
        }
        "resolve_new_post" => {
            let is_main = input
                .get("is_main_query")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            let page_id = input.get("page_id").and_then(Json::as_i64);
            let p = input.get("p").and_then(Json::as_i64);
            let post_status = input.get("post_status").and_then(Json::as_str);
            let can_edit = input
                .get("can_edit_post")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            json!(bt::resolve_template_for_new_post(
                is_main,
                page_id,
                p,
                post_status,
                can_edit
            ))
        }
        "resolve_block_template" => {
            let template_type = input
                .get("template_type")
                .and_then(Json::as_str)
                .unwrap_or("");
            let hierarchy: Vec<String> = input
                .get("template_hierarchy")
                .and_then(Json::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Json::as_str)
                        .map(ToString::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let fallback = input
                .get("fallback_template")
                .and_then(Json::as_str)
                .unwrap_or("");
            let stylesheet_dir = input
                .get("stylesheet_dir")
                .and_then(Json::as_str)
                .unwrap_or("");
            let template_dir = input
                .get("template_dir")
                .and_then(Json::as_str)
                .unwrap_or("");
            let parent_theme = input
                .get("parent_theme")
                .and_then(Json::as_str)
                .unwrap_or("");
            let candidates: Vec<bt::BlockTemplate> = input
                .get("candidates")
                .and_then(Json::as_array)
                .map(|a| a.iter().map(block_template_from_json).collect())
                .unwrap_or_default();
            let res = bt::resolve_block_template_from_candidates(
                template_type,
                &hierarchy,
                fallback,
                stylesheet_dir,
                template_dir,
                parent_theme,
                candidates,
                |_| None,
            );
            match res {
                Some(t) => json!(t.slug),
                None => Json::Null,
            }
        }
        "locate_block_template" => {
            let template = input.get("template").and_then(Json::as_str).unwrap_or("");
            let template_type = input.get("type").and_then(Json::as_str).unwrap_or("");
            let templates: Vec<String> = input
                .get("templates")
                .and_then(Json::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Json::as_str)
                        .map(ToString::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let supports = input
                .get("supports_block_templates")
                .and_then(Json::as_bool)
                .unwrap_or(true);
            let logged_in = input
                .get("is_user_logged_in")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            let stylesheet_dir = input
                .get("stylesheet_dir")
                .and_then(Json::as_str)
                .unwrap_or("");
            let template_dir = input
                .get("template_dir")
                .and_then(Json::as_str)
                .unwrap_or("");
            let canvas_path = input
                .get("canvas_path")
                .and_then(Json::as_str)
                .unwrap_or("template-canvas.php");
            let candidates: Vec<bt::BlockTemplate> = input
                .get("candidates")
                .and_then(Json::as_array)
                .map(|a| a.iter().map(block_template_from_json).collect())
                .unwrap_or_default();
            let res = bt::locate_block_template_with(
                template,
                template_type,
                &templates,
                supports,
                logged_in,
                false,
                stylesheet_dir,
                template_dir,
                "",
                canvas_path,
                candidates,
                |_| None,
                |_| None,
                |_| String::new(),
            );
            json!({
                "returned_path": res.returned_path,
                "current_template_id": res.current_template_id,
                "current_template_content": res.current_template_content,
            })
        }
        "add_skip_link" => {
            let html = input.get("html").and_then(Json::as_str).unwrap_or("");
            json!(bt::block_template_add_skip_link(html))
        }
        other => return Err(format!("unknown block-template-api op: {other}").into()),
    };
    Ok(crate::php_json(&wprs_php::Value::from_json(out)))
}

fn ftp(function: &str, input: Json) -> Result<Json> {
    Ok(crate::ftp_vectors::replay(function, input))
}

fn ftp_ext(function: &str, input: Json) -> Result<Json> {
    Ok(crate::ftp_ext_vectors::replay(function, input))
}

fn requests_ext(function: &str, input: Json) -> Result<Json> {
    crate::requests_ext_vectors::replay(function, input)
}

fn requests_transport(function: &str, input: Json) -> Result<Json> {
    crate::requests_transport_vectors::replay(function, input)
}

fn pclzip_core(function: &str, input: Json) -> Result<Json> {
    crate::pclzip_core_vectors::replay(function, input)
}

fn pclzip_ops(function: &str, input: Json) -> Result<Json> {
    crate::pclzip_ops_vectors::replay(function, input)
}

#[cfg(test)]
mod tests {
    use super::VECTORS;

    #[test]
    fn vector_names_are_unique() {
        let mut names: Vec<_> = VECTORS.iter().map(|(name, _)| *name).collect();
        names.sort_unstable();
        let count = names.len();
        names.dedup();
        assert_eq!(names.len(), count, "duplicate name in VECTORS");
    }
}
