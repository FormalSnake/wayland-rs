#![cfg(feature = "server_system")]

#[macro_use]
mod helpers;

use helpers::{globals, roundtrip, wayc, ways, TestServer};

use ways::protocol::{wl_compositor, wl_output, wl_surface};

// A panic cannot unwind through libwayland's dispatch: a handler that panics
// costs its client the connection and leaves the server running.
#[test]
fn panicking_handlers_disconnect_their_client() {
    let mut server = TestServer::new();
    let dh = server.display.handle();
    dh.create_global::<ServerHandler, wl_output::WlOutput, _>(3, ());
    dh.create_global::<ServerHandler, wl_compositor::WlCompositor, _>(4, ());
    let mut server_ddata = ServerHandler::default();

    // a request handler
    let (_, mut client) = server.add_client();
    let mut client_ddata = ClientHandler::new();
    let qh = client.event_queue.handle();
    let registry = client.display.get_registry(&qh, ());
    roundtrip(&mut client, &mut server, &mut client_ddata, &mut server_ddata).unwrap();
    let compositor = client_ddata
        .globals
        .bind::<wayc::protocol::wl_compositor::WlCompositor, _, _>(&qh, &registry, 4..=4, ())
        .unwrap();
    let surface = compositor.create_surface(&qh, ());
    roundtrip(&mut client, &mut server, &mut client_ddata, &mut server_ddata).unwrap();
    surface.set_buffer_scale(1);
    assert!(roundtrip(&mut client, &mut server, &mut client_ddata, &mut server_ddata).is_err());
    // its surface's destructor panics as well, as the client goes
    assert_eq!(server_ddata.surfaces_destroyed, 1);

    // a global's bind
    let (_, mut client) = server.add_client();
    let mut client_ddata = ClientHandler::new();
    let qh = client.event_queue.handle();
    let registry = client.display.get_registry(&qh, ());
    roundtrip(&mut client, &mut server, &mut client_ddata, &mut server_ddata).unwrap();
    client_ddata
        .globals
        .bind::<wayc::protocol::wl_output::WlOutput, _, _>(&qh, &registry, 3..=3, ())
        .unwrap();
    assert!(roundtrip(&mut client, &mut server, &mut client_ddata, &mut server_ddata).is_err());

    // the server still serves a new client
    let (_, mut client) = server.add_client();
    let mut client_ddata = ClientHandler::new();
    let qh = client.event_queue.handle();
    let registry = client.display.get_registry(&qh, ());
    roundtrip(&mut client, &mut server, &mut client_ddata, &mut server_ddata).unwrap();
    let compositor = client_ddata
        .globals
        .bind::<wayc::protocol::wl_compositor::WlCompositor, _, _>(&qh, &registry, 4..=4, ())
        .unwrap();
    compositor.create_surface(&qh, ());
    roundtrip(&mut client, &mut server, &mut client_ddata, &mut server_ddata).unwrap();
    assert_eq!(server_ddata.surfaces_created, 2);
}

#[derive(Default)]
struct ServerHandler {
    surfaces_created: u32,
    surfaces_destroyed: u32,
}

impl ways::GlobalDispatch<wl_output::WlOutput, ()> for ServerHandler {
    fn bind(
        _: &mut Self,
        _: &ways::DisplayHandle,
        _: &ways::Client,
        _: ways::New<wl_output::WlOutput>,
        _: &(),
        _: &mut ways::DataInit<'_, Self>,
    ) {
        panic!("bind");
    }
}

impl ways::Dispatch<wl_output::WlOutput, ()> for ServerHandler {
    fn request(
        _: &mut Self,
        _: &ways::Client,
        _: &wl_output::WlOutput,
        _: wl_output::Request,
        _: &(),
        _: &ways::DisplayHandle,
        _: &mut ways::DataInit<'_, Self>,
    ) {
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
            data_init.init(id, ());
            state.surfaces_created += 1;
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
        panic!("request");
    }

    fn destroyed(state: &mut Self, _: ways::backend::ClientId, _: &wl_surface::WlSurface, _: &()) {
        state.surfaces_destroyed += 1;
        panic!("destroyed");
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
