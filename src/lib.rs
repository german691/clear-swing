//! Clear Swing: grass and flowers do not get in the way of the crosshair.
//!
//! - The plants have no outline for players, so every look goes through them and they are still drawn.
//! - With an empty hand or shears they can be aimed at as in vanilla: the plants on the look are
//!   shown, on this client only, as a lookalike block of this mod that does have the outline. A
//!   click on one acts on the real plant.
//! - Tilling, flattening or placing where a plant is takes the plant away first, on the server.
mod plants;

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use mod_api::{
    Block, BlockShapes, BlockStateProperty, BlocksEvent, ClientHost, ClientTickPreEvent, Flow, Hooks, HostSide,
    Identifier, RegisterBlockTintSourcesEvent, RegistrationContext, RightClickBlockEvent,
    ServerHost, ShapeEntityKind, VanillaBlockShapes, VanillaBlockShapesEvent, VanillaShape,
    VanillaTint,
};

/// How far the lookalikes are set: past the reach of a creative player.
const REACH: f64 = 6.0;
const FLATTENABLE: &str = "clear_swing:flattenable";
const TILLABLE: &str = "clear_swing:tillable";

/// Where this client shows a lookalike now.
static SHOWN: Mutex<Vec<[i32; 3]>> = Mutex::new(Vec::new());

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn vanilla_block_shapes(&self, _: &RegistrationContext, event: &mut VanillaBlockShapesEvent<'_>) {
        let mut shapes = VanillaBlockShapes::new(plants::PLANTS.map(|path| format!("minecraft:{path}")));
        let nothing = BlockShapes {
            properties: Vec::new(),
            values: BTreeMap::new(),
            default: Some(Vec::new()),
        };
        shapes.outline_context_shapes.insert(ShapeEntityKind::Player, VanillaShape::Table(nothing));
        event.shapes.push(shapes);
    }

    fn blocks(&self, _: &RegistrationContext, event: &mut BlocksEvent<'_>) {
        event.blocks.extend(plants::PLANTS.map(|path| {
            let mut block =
                Block::new(format!("clear_swing:{path}"), format!("minecraft:{path}")).with_item(false);
            if plants::SINKING.contains(&path) {
                let values = (0..16).map(|step| step.to_string()).collect();
                block.state_properties.insert("sunk".into(), BlockStateProperty::Enum { values });
                block.default_state.insert("sunk".into(), "0".into());
            }
            block
        }));
    }

    fn register_block_tint_sources(
        &self,
        _: &RegistrationContext,
        event: &mut RegisterBlockTintSourcesEvent<'_>,
    ) {
        let ids = |paths: &[&str]| paths.iter().map(|path| format!("clear_swing:{path}")).collect();
        let sources = &mut event.sources;
        sources.register(vec![VanillaTint::Grass.into()], ids(&["short_grass", "fern", "bush"]));
        sources.register(vec![VanillaTint::DoubleTallGrass.into()], ids(&["tall_grass", "large_fern"]));
        sources.register(vec![VanillaTint::DryFoliage.into()], ids(&["leaf_litter"]));
        // The petals' faces are index 0, white; their stems are index 1.
        sources.register(
            vec![VanillaTint::Constant(0xFFFF_FFFF).into(), VanillaTint::Grass.into()],
            ids(&["pink_petals", "wildflowers"]),
        );
    }

    /// Before the window's tick, so a click of this tick already finds the plant.
    fn client_tick_pre(&self, host: &mut dyn ClientHost, _: &mut ClientTickPreEvent) {
        let wanted = plants_on_the_look(host).unwrap_or_default();
        let mut shown = SHOWN.lock().unwrap_or_else(PoisonError::into_inner);
        for pos in shown.iter().filter(|pos| !wanted.iter().any(|(other, _)| other == *pos)) {
            host.client_reset_block(*pos);
        }
        shown.clear();
        for (pos, state) in wanted {
            // The mark only takes where the lookalike is still there; a server's update ends it.
            if host.client_set_block_targeting(pos, true)
                || (host.client_set_block(pos, state) && host.client_set_block_targeting(pos, true))
            {
                shown.push(pos);
            }
        }
    }

    /// Before using the item on the ground, removes the plant on it, with its drops.
    fn right_click_block(&self, host: HostSide<'_>, event: &mut RightClickBlockEvent<'_>) -> Flow {
        if let HostSide::Server(host) = host {
            remove_plant(host, event);
        }
        Flow::Continue
    }
}

/// The plants this player looks at and may aim at with what is in hand, as their lookalikes.
fn plants_on_the_look(host: &dyn ClientHost) -> Option<Vec<([i32; 3], mod_api::BlockState)>> {
    let player = host.local_player()?;
    let hand = host.living(player.entity())?.hand_item(host, mod_api::Hand::Main);
    let item = hand.filter(|stack| stack.count() > 0).map(|stack| stack.item().id(host));
    if !plants::aims_at_plants(item.as_deref()) {
        return None;
    }
    let level = player.level(host)?;
    let eye = player.entity().eye_position(host)?;
    let look = player.entity().view_vector(host)?;
    let mut found = Vec::new();
    for pos in plants::cells(eye, look, REACH) {
        let Some(name) = level.block_state(host, pos).and_then(|state| host.block_state_string(state)) else {
            continue;
        };
        if let Some(state) = plants::lookalike(&name, pos).and_then(|name| host.block_state_id(&name)) {
            found.push((pos, state));
        }
    }
    Some(found)
}

fn remove_plant(host: &mut dyn ServerHost, event: &RightClickBlockEvent<'_>) -> Option<()> {
    let click = event.click;
    let item = click.stack?.item();
    let player = host.player(click.player)?;
    let level = player.level(host)?;
    let ground = level.block(host, click.pos)?;
    let destination = [0, 1, 2].map(|i| click.pos[i].saturating_add(click.hit.face[i]));
    let plant = level.block(host, destination)?;
    plants::lookalike(&plant.id(host), destination)?;
    let is = |tag: &str| {
        let id = Identifier::parse(tag).ok()?;
        let tags = host.tags();
        tags.is_in_tag(item, tags.key(&id)?)
    };
    let remove = if is("minecraft:hoes")? {
        host.block_in_tag(ground, TILLABLE)?
    } else if is("minecraft:shovels")? {
        host.block_in_tag(ground, FLATTENABLE)?
    } else {
        // The game already replaces the grass when placing; the flowers do not.
        host.item_block(item).is_some() && !host.block_in_tag(plant, "minecraft:replaceable")?
    };
    if remove {
        let _ = level.destroy_block(host, destination, true, None, false);
        // The player's own game saw the plant in the way, so it did not swing the hand.
        if let Some(living) = host.living(player.entity()) {
            living.swing(host, click.hand, true);
        }
    }
    Some(())
}
