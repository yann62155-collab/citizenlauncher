fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "Citizen");
        res.set("FileDescription", "Citizen - launcher et installateur");
        let _ = res.compile();
    }
}
