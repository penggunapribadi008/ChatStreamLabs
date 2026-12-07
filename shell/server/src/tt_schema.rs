// DIBUAT OTOMATIS oleh shell/server/tools/gen-tt-schema.js dari tiktok-live-proto v3. JANGAN diedit tangan.
// Hanya pesan/field yang dipakai aplikasi; field lain dilewati saat dekode.
#[derive(Clone, Copy, Debug)]
pub enum K { Str, Bytes, Bool, Int, I64, U64, Msg(&'static str), RepMsg(&'static str), RepStr, Map }
pub struct F { pub n: u32, pub name: &'static str, pub k: K }
pub fn schema(msg: &str) -> Option<&'static [F]> {
    Some(match msg {
        "ProtoMessageFetchResult" => &[
            F { n: 1, name: "messages", k: K::RepMsg("BaseProtoMessage") },
            F { n: 2, name: "cursor", k: K::Str },
            F { n: 5, name: "internalExt", k: K::Str },
            F { n: 9, name: "needAck", k: K::Bool },
            F { n: 10, name: "pushServer", k: K::Str },
            F { n: 7, name: "routeParams", k: K::Map },
        ],
        "BaseProtoMessage" => &[
            F { n: 1, name: "method", k: K::Str },
            F { n: 2, name: "payload", k: K::Bytes },
        ],
        "ProtoMessageFetchResult_RouteParamsEntry" => &[
            F { n: 1, name: "key", k: K::Str },
            F { n: 2, name: "value", k: K::Str },
        ],
        "WebcastPushFrame" => &[
            F { n: 2, name: "logId", k: K::I64 },
            F { n: 6, name: "payloadEncoding", k: K::Str },
            F { n: 7, name: "payloadType", k: K::Str },
            F { n: 8, name: "payload", k: K::Bytes },
        ],
        "User" => &[
            F { n: 3, name: "nickname", k: K::Str },
            F { n: 38, name: "displayId", k: K::Str },
            F { n: 9, name: "avatarThumb", k: K::Msg("ImageModel") },
            F { n: 10, name: "avatarMedium", k: K::Msg("ImageModel") },
            F { n: 11, name: "avatarLarge", k: K::Msg("ImageModel") },
            F { n: 32, name: "userAttr", k: K::Msg("UserAttr") },
        ],
        "UserAttr" => &[
            F { n: 2, name: "isAdmin", k: K::Bool },
        ],
        "ImageModel" => &[
            F { n: 1, name: "urlList", k: K::RepStr },
        ],
        "CommonMessageData" => &[
            F { n: 8, name: "displayText", k: K::Msg("Text") },
        ],
        "Text" => &[
            F { n: 1, name: "key", k: K::Str },
        ],
        "WebcastChatMessage" => &[
            F { n: 2, name: "user", k: K::Msg("User") },
            F { n: 3, name: "content", k: K::Str },
        ],
        "WebcastMemberMessage" => &[
            F { n: 2, name: "user", k: K::Msg("User") },
        ],
        "WebcastSocialMessage" => &[
            F { n: 1, name: "common", k: K::Msg("CommonMessageData") },
            F { n: 2, name: "user", k: K::Msg("User") },
            F { n: 4, name: "action", k: K::I64 },
        ],
        "WebcastGiftMessage" => &[
            F { n: 7, name: "user", k: K::Msg("User") },
            F { n: 2, name: "giftId", k: K::I64 },
            F { n: 5, name: "repeatCount", k: K::Int },
            F { n: 9, name: "repeatEnd", k: K::Int },
            F { n: 15, name: "gift", k: K::Msg("Gift") },
        ],
        "Gift" => &[
            F { n: 1, name: "image", k: K::Msg("ImageModel") },
            F { n: 12, name: "diamondCount", k: K::Int },
            F { n: 16, name: "name", k: K::Str },
            F { n: 21, name: "icon", k: K::Msg("ImageModel") },
        ],
        "WebcastLikeMessage" => &[
            F { n: 5, name: "user", k: K::Msg("User") },
            F { n: 2, name: "count", k: K::Int },
            F { n: 3, name: "total", k: K::I64 },
        ],
        "WebcastRoomUserSeqMessage" => &[
            F { n: 3, name: "total", k: K::I64 },
        ],
        "WebcastControlMessage" => &[
            F { n: 2, name: "action", k: K::Int },
        ],
        _ => return None,
    })
}
