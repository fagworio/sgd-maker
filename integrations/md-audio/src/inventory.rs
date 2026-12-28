use serde::{Deserialize, Serialize};
use sgd_maker_md_ir::model::IrItemKind;
use std::fmt::Write as _;

pub const MAX_MD07_INVENTORY_SLOTS: usize = 12;
pub const MD07_SRAM_CART_BYTES: usize = 65_536;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InventoryCompileError {
    EmptyInventory,
    TooManyItems { count: usize, max: usize },
    NonAsciiItemName { id: u32, name: String },
    ItemNameTooLong { id: u32, len: usize },
    SramOverflow { needed: usize, max: usize },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InventoryEntrySpec {
    pub id: u32,
    pub name: String,
    pub kind: IrItemKind,
    pub hp_restore: u16,
    pub mp_restore: u16,
    pub cures_poison: bool,
    pub atk_bonus: i16,
    pub def_bonus: i16,
    #[serde(default)]
    pub spi_bonus: i16,
    #[serde(default)]
    pub agi_bonus: i16,
    pub price: u16,
    pub initial_qty: u8,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SramLayoutSpec {
    pub sram_base_addr: u32,
    pub odd_byte_stride: u8,
    pub slot_count: u8,
    pub slot_payload_bytes: u16,
    pub total_sram_bytes_used: u32,
    pub fits_64k_cart: bool,
}

impl SramLayoutSpec {
    pub const fn md07_default() -> Self {
        let slot_payload_bytes = 96;
        let slot_count = 2;
        let total = (slot_payload_bytes as u32) * (slot_count as u32);
        Self {
            sram_base_addr: 0x0020_0001,
            odd_byte_stride: 2,
            slot_count,
            slot_payload_bytes,
            total_sram_bytes_used: total,
            fits_64k_cart: total <= (MD07_SRAM_CART_BYTES as u32 / 2),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Md07BudgetReport {
    pub bgm_explore_vgm_bytes: usize,
    pub bgm_battle_vgm_bytes: usize,
    pub bgm_victory_vgm_bytes: usize,
    pub sfx_wav_total_bytes: usize,
    pub inventory_item_count: usize,
    pub sram: SramLayoutSpec,
    pub audio_and_sram_fit: bool,
}

pub fn default_md07_items() -> Vec<InventoryEntrySpec> {
    vec![
        InventoryEntrySpec {
            id: 1,
            name: "Potion".to_string(),
            kind: IrItemKind::Medicine,
            hp_restore: 45,
            mp_restore: 0,
            cures_poison: false,
            atk_bonus: 0,
            def_bonus: 0,
            spi_bonus: 0,
            agi_bonus: 0,
            price: 20,
            initial_qty: 3,
            description: "Restores 45 HP".to_string(),
        },
        InventoryEntrySpec {
            id: 2,
            name: "Ether".to_string(),
            kind: IrItemKind::Medicine,
            hp_restore: 0,
            mp_restore: 12,
            cures_poison: false,
            atk_bonus: 0,
            def_bonus: 0,
            spi_bonus: 0,
            agi_bonus: 0,
            price: 45,
            initial_qty: 2,
            description: "Restores 12 MP".to_string(),
        },
        InventoryEntrySpec {
            id: 3,
            name: "Antidote".to_string(),
            kind: IrItemKind::Medicine,
            hp_restore: 0,
            mp_restore: 0,
            cures_poison: true,
            atk_bonus: 0,
            def_bonus: 0,
            spi_bonus: 0,
            agi_bonus: 0,
            price: 15,
            initial_qty: 2,
            description: "Cures Poison state".to_string(),
        },
        InventoryEntrySpec {
            id: 4,
            name: "BronzeSword".to_string(),
            kind: IrItemKind::Weapon,
            hp_restore: 0,
            mp_restore: 0,
            cures_poison: false,
            atk_bonus: 4,
            def_bonus: 0,
            spi_bonus: 0,
            agi_bonus: 0,
            price: 60,
            initial_qty: 1,
            description: "Weapon ATK+4".to_string(),
        },
        InventoryEntrySpec {
            id: 5,
            name: "SteelBlade".to_string(),
            kind: IrItemKind::Weapon,
            hp_restore: 0,
            mp_restore: 0,
            cures_poison: false,
            atk_bonus: 10,
            def_bonus: 0,
            spi_bonus: 0,
            agi_bonus: 0,
            price: 140,
            initial_qty: 1,
            description: "Weapon ATK+10".to_string(),
        },
        InventoryEntrySpec {
            id: 6,
            name: "OakShield".to_string(),
            kind: IrItemKind::Shield,
            hp_restore: 0,
            mp_restore: 0,
            cures_poison: false,
            atk_bonus: 0,
            def_bonus: 5,
            spi_bonus: 0,
            agi_bonus: 0,
            price: 80,
            initial_qty: 1,
            description: "Shield DEF+5".to_string(),
        },
        InventoryEntrySpec {
            id: 7,
            name: "LeatherArmor".to_string(),
            kind: IrItemKind::Armor,
            hp_restore: 0,
            mp_restore: 0,
            cures_poison: false,
            atk_bonus: 0,
            def_bonus: 6,
            spi_bonus: 0,
            agi_bonus: 0,
            price: 110,
            initial_qty: 1,
            description: "Armor DEF+6".to_string(),
        },
        InventoryEntrySpec {
            id: 8,
            name: "IronHelm".to_string(),
            kind: IrItemKind::Helmet,
            hp_restore: 0,
            mp_restore: 0,
            cures_poison: false,
            atk_bonus: 0,
            def_bonus: 3,
            spi_bonus: 2,
            agi_bonus: 0,
            price: 95,
            initial_qty: 1,
            description: "Helmet DEF+3 SPI+2".to_string(),
        },
        InventoryEntrySpec {
            id: 9,
            name: "SpeedRing".to_string(),
            kind: IrItemKind::Accessory,
            hp_restore: 0,
            mp_restore: 0,
            cures_poison: false,
            atk_bonus: 0,
            def_bonus: 0,
            spi_bonus: 2,
            agi_bonus: 4,
            price: 130,
            initial_qty: 1,
            description: "Accessory SPI+2 AGI+4".to_string(),
        },
    ]
}

fn item_kind_code(kind: IrItemKind) -> u8 {
    match kind {
        IrItemKind::Common => 0,
        IrItemKind::Weapon => 1,
        IrItemKind::Shield => 2,
        IrItemKind::Armor => 3,
        IrItemKind::Helmet => 4,
        IrItemKind::Accessory => 5,
        IrItemKind::Medicine => 6,
        IrItemKind::Book => 7,
        IrItemKind::Material => 8,
        IrItemKind::Special => 9,
        IrItemKind::Switch => 10,
        IrItemKind::Unknown => 255,
    }
}

pub fn compile_inventory_header(
    items: &[InventoryEntrySpec],
    sram: &SramLayoutSpec,
) -> Result<String, InventoryCompileError> {
    if items.is_empty() {
        return Err(InventoryCompileError::EmptyInventory);
    }
    if items.len() > MAX_MD07_INVENTORY_SLOTS {
        return Err(InventoryCompileError::TooManyItems {
            count: items.len(),
            max: MAX_MD07_INVENTORY_SLOTS,
        });
    }
    if !sram.fits_64k_cart {
        return Err(InventoryCompileError::SramOverflow {
            needed: sram.total_sram_bytes_used as usize,
            max: MD07_SRAM_CART_BYTES / 2,
        });
    }
    for item in items {
        if !item.name.is_ascii() {
            return Err(InventoryCompileError::NonAsciiItemName {
                id: item.id,
                name: item.name.clone(),
            });
        }
        if item.name.len() > 15 {
            return Err(InventoryCompileError::ItemNameTooLong {
                id: item.id,
                len: item.name.len(),
            });
        }
    }

    let mut out = String::new();
    out.push_str("#ifndef MD07_INVENTORY_H\n#define MD07_INVENTORY_H\n\n");
    out.push_str("#include <genesis.h>\n\n");
    let _ = writeln!(out, "#define MD07_ITEM_COUNT {}", items.len());
    let _ = writeln!(out, "#define MD07_MAX_INV_SLOTS {MAX_MD07_INVENTORY_SLOTS}");
    let _ = writeln!(out, "#define MD07_SRAM_SLOTS {}", sram.slot_count);
    let _ = writeln!(
        out,
        "#define MD07_SRAM_SLOT_BYTES {}",
        sram.slot_payload_bytes
    );
    out.push_str(
        "\n#define ITEM_KIND_WEAPON 1\n\
         #define ITEM_KIND_SHIELD 2\n\
         #define ITEM_KIND_ARMOR 3\n\
         #define ITEM_KIND_HELMET 4\n\
         #define ITEM_KIND_ACCESSORY 5\n\
         #define ITEM_KIND_MEDICINE 6\n\
         #define EQUIP_SLOT_WEAPON 0\n\
         #define EQUIP_SLOT_SHIELD 1\n\
         #define EQUIP_SLOT_ARMOR 2\n\
         #define EQUIP_SLOT_HELMET 3\n\
         #define EQUIP_SLOT_ACCESSORY 4\n\
         #define MD07_EQUIP_SLOT_COUNT 5\n\n",
    );
    out.push_str(
        "typedef struct {\n\
         \tu16 id;\n\
         \tconst char *name;\n\
         \tu8 kind;\n\
         \tu16 hp_restore;\n\
         \tu16 mp_restore;\n\
         \tu8 cures_poison;\n\
         \ts16 atk_bonus;\n\
         \ts16 def_bonus;\n\
         \ts16 spi_bonus;\n\
         \ts16 agi_bonus;\n\
         \tu16 price;\n\
         \tu8 initial_qty;\n\
         \tconst char *description;\n\
         } Md07ItemDef;\n\n",
    );
    let _ = writeln!(
        out,
        "static const Md07ItemDef md07_items[MD07_ITEM_COUNT] = {{"
    );
    for item in items {
        let desc = if item.description.is_ascii() {
            item.description.as_str()
        } else {
            ""
        };
        let _ = writeln!(
            out,
            "\t{{ {}, \"{}\", {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, \"{}\" }},",
            item.id,
            item.name,
            item_kind_code(item.kind),
            item.hp_restore,
            item.mp_restore,
            u8::from(item.cures_poison),
            item.atk_bonus,
            item.def_bonus,
            item.spi_bonus,
            item.agi_bonus,
            item.price,
            item.initial_qty,
            desc
        );
    }
    out.push_str("};\n\n#endif\n");
    Ok(out)
}
