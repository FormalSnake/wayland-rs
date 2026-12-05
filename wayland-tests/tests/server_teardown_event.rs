#![cfg(feature = "server_system")]

#[macro_use]
mod helpers;

use helpers::{globals, roundtrip, wayc, ways, TestServer};

use ways::{
    protocol::{wl_compositor, wl_output, wl_surface},
    Resource,
};

// libwayland destroys a disconnected client's resources in id order. A
// destructor that sends one of the later, still alive resources an event
// naming another of them used to panic resolving their client. The rust
// backend marks every resource dead before it runs a destructor.
#[test]
fn event_to_client_being_destroyed() {
    let mut server = TestServer::new();
    let dh = server.display.handle();
    dh.create_global::<ServerHandler, wl_output::WlOutput, _>(3, ());
    dh.create_global::<ServerHandler, wl_compositor::WlCompositor, _>(4, ());
    let mut server_ddata = ServerHandler::default();

    let (_, mut client) = server.add_client();
    let mut client_ddata = ClientHandler::new();
    let qh = client.event_queue.handle();

    let registry = client.display.get_registry(&qh, ());
    roundtrip(&mut client, &mut server, &mut client_ddata, &mut server_ddata).unwrap();

    let globals = &client_ddata.globals;
    let _first = globals
        .bind::<wayc::protocol::wl_output::WlOutput, _, _>(&qh, &registry, 3..=3, ())
        .unwrap();
    let compositor = globals
        .bind::<wayc::protocol::wl_compositor::WlCompositor, _, _>(&qh, &registry, 4..=4, ())
        .unwrap();
    let _surface = compositor.create_surface(&qh, ());
    let _second = globals
        .bind::<wayc::protocol::wl_output::WlOutput, _, _>(&qh, &registry, 3..=3, ())
        .unwrap();
    roundtrip(&mut client, &mut server, &mut client_ddata, &mut server_ddata).unwrap();

    assert_eq!(server_ddata.outputs.len(), 2);
    assert!(server_ddata.surface.is_some());

    drop(client);
    server.answer(&mut server_ddata);

    assert!(server_ddata.sent_in_destructor);
}

#[derive(Default)]
struct ServerHandler {
    outputs: Vec<wl_output::WlOutput>,
    surface: Option<wl_surface::WlSurface>,
    sent_in_destructor: bool,
}

impl ways::GlobalDispatch<wl_output::WlOutput, ()> for ServerHandler {
    fn bind(
        state: &mut Self,
        _: &ways::DisplayHandle,
        _: &ways::Client,
        output: ways::New<wl_output::WlOutput>,
        _: &(),
        data_init: &mut ways::DataInit<'_, Self>,
    ) {
        let first = state.outputs.is_empty();
        state.outputs.push(data_init.init(output, first));
    }
}

impl ways::Dispatch<wl_output::WlOutput, bool> for ServerHandler {
    fn request(
        _: &mut Self,
        _: &ways::Client,
        _: &wl_output::WlOutput,
        _: wl_output::Request,
        _: &bool,
        _: &ways::DisplayHandle,
        _: &mut ways::DataInit<'_, Self>,
    ) {
    }

    fn destroyed(
        state: &mut Self,
        _: ways::backend::ClientId,
        _: &wl_output::WlOutput,
        first: &bool,
    ) {
        if !*first {
            return;
        }
        let surface = state.surface.as_ref().unwrap();
        let second = &state.outputs[1];
        assert!(surface.is_alive() && second.is_alive());
        surface.enter(second);
        surface.post_error(wl_surface::Error::InvalidScale, "posted in a destructor");
        state.sent_in_destructor = true;
    }
}

impl ways::GlobalDispatch<wl_compositor::WlCompositor, ()> for ServerHandler {
    fn bind(
        _: &mut Self,
        _: &ways::DisplayHandle,
        _: &ways::Client,
        compositor: ways::New<wl_compositor::WlCompositor>,
        _: &(),
        data_init: &mut ways::DataInit<'_, Self>,
    ) {
        data_init.init(compositor, ());
    }
}

impl ways::Dispatch<wl_compositor::WlCompositor, ()> for ServerHandler {
    fn request(
        state: &mut Self,
        _: &ways::Client,
        _: &wl_compositor::WlCompositor,
        request: wl_compositor::Request,
        _: &(),
        _: &ways::DisplayHandle,
        data_init: &mut ways::DataInit<'_, Self>,
    ) {
        if let wl_compositor::Request::CreateSurface { id } = request {
            state.surface = Some(data_init.init(id, ()));
        }
    }
}

impl ways::Dispatch<wl_surface::WlSurface, ()> for ServerHandler {
    fn request(
        _: &mut Self,
        _: &ways::Client,
        _: &wl_surface::WlSurface,
        _: wl_surface::Request,
        _: &(),
        _: &ways::DisplayHandle,
        _: &mut ways::DataInit<'_, Self>,
    ) {
    }
}

struct ClientHandler {
    globals: globals::GlobalList,
}

impl ClientHandler {
    fn new() -> ClientHandler {
        ClientHandler { globals: Default::default() }
    }
}

impl AsMut<globals::GlobalList> for ClientHandler {
    fn as_mut(&mut self) -> &mut globals::GlobalList {
        &mut self.globals
    }
}

wayc::delegate_dispatch!(ClientHandler:
    [wayc::protocol::wl_registry::WlRegistry: ()] => globals::GlobalList
);

client_ignore_impl!(ClientHandler => [
    wayc::protocol::wl_output::WlOutput,
    wayc::protocol::wl_compositor::WlCompositor,
    wayc::protocol::wl_surface::WlSurface
]);
